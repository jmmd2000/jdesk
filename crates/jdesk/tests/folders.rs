//! What a folder may make an agent run, and what a client can ask of a folder.

// The lint allows `unwrap` in tests, but it can't tell that the helper functions here are test code.
#![allow(clippy::unwrap_used)]

#[path = "common/agent.rs"]
mod agent;
#[path = "common/browser.rs"]
mod browser;
mod common;

use std::fs;
use std::os::unix::fs::{PermissionsExt, symlink};
use std::path::Path;
use std::process::{Command, Stdio};

use agent::{Desk, ends};
use serde_json::{Value, json};

fn error_code(reply: &Value) -> &str {
    reply["error"]["data"]["code"].as_str().unwrap_or("none")
}

fn write_server(folder: &Path, command: &str) {
    let servers =
        json!({ "mcpServers": { "notes": { "command": command, "args": ["--port", "4"] } } });
    fs::write(folder.join(".mcp.json"), servers.to_string()).unwrap();
}

#[test]
fn a_folder_that_runs_something_is_asked_about_before_every_start() {
    let mut desk = Desk::open_with(vec![("JDESK_IDLE_MINUTES", "0.033".to_string())]);
    let folder = desk.folder("work", &json!({ "prompts": { "Hello": [ends()] } }));
    write_server(&folder, "notes-server");
    let start = json!({ "folder": folder, "agent": "claude", "text": "Hello" });
    let refused = desk.client.ask("chat.start", start.clone());
    assert_eq!(error_code(&refused), "folder_not_trusted");
    let list = desk.client.result("chats.list", json!({}));
    assert_eq!(list["rows"], json!([]));

    // The path may end with a slash.
    let with_slash = format!("{}/", folder.display());
    let inspect = json!({ "folder": with_slash, "agent": "claude" });
    let inspection = desk.client.result("folder.inspect", inspect.clone());
    assert_eq!(inspection["folder"], json!(folder));
    let run = json!({ "kind": "mcp_server", "runs": "notes-server --port 4", "file": ".mcp.json" });
    assert_eq!(inspection["runs"], json!([run]));
    let trust = |inspection: &Value| json!({ "folder": folder, "agent": "claude", "listed": inspection["listed"] });

    // The list that was shown is not the one the folder has now.
    write_server(&folder, "another-server");
    let changed = desk.client.ask("folder.trust", trust(&inspection));
    assert_eq!(error_code(&changed), "folder_changed");
    let inspection = desk.client.result("folder.inspect", inspect);
    desk.client.result("folder.trust", trust(&inspection));
    let id = desk.client.result("chat.start", start)["chat_id"]
        .as_str()
        .unwrap()
        .to_string();
    desk.wait_until(|desk| desk.statuses(&id) == ["ended"]);
    desk.wait_until(|desk| desk.scopes().is_empty());

    // A yes covers the list that was shown, and no later one.
    write_server(&folder, "third-server");
    let prompt = json!({ "chat_id": id, "text": "Hello" });
    let refused = desk.client.ask("chat.prompt", prompt.clone());
    assert_eq!(error_code(&refused), "folder_not_trusted");
    let refused = desk
        .client
        .ask("chat.releaseQueue", json!({ "chat_id": id }));
    assert_eq!(error_code(&refused), "folder_not_trusted");
    assert_eq!(desk.waiting(&id), Vec::<Value>::new());
    assert_eq!(desk.scopes(), Vec::<String>::new());

    write_server(&folder, "another-server");
    desk.client.result("chat.prompt", prompt);
    desk.wait_until(|desk| desk.statuses(&id) == ["ended", "ended"]);
    desk.close();
}

#[test]
fn a_yes_for_one_agent_is_not_one_for_another() {
    let mut desk = Desk::open();
    let folder = desk.folder("work", &json!({ "prompts": { "Hello": [ends()] } }));
    write_server(&folder, "notes-server");
    fs::create_dir(folder.join(".codex")).unwrap();
    let server = "[mcp_servers.notes]\ncommand = \"notes-server\"\n";
    fs::write(folder.join(".codex/config.toml"), server).unwrap();
    let inspect = json!({ "folder": folder, "agent": "claude" });
    let listed = desk.client.result("folder.inspect", inspect)["listed"].clone();
    let trust = json!({ "folder": folder, "agent": "claude", "listed": listed });
    desk.client.result("folder.trust", trust);
    let start = json!({ "folder": folder, "agent": "codex", "text": "Hello" });
    let refused = desk.client.ask("chat.start", start);
    assert_eq!(error_code(&refused), "folder_not_trusted");
    desk.close();
}

/// Runs `git` with no settings of this computer's user.
fn git(folder: &Path, arguments: &[&str]) {
    let status = Command::new("git")
        .arg("-C")
        .arg(folder)
        .args(["-c", "user.name=Test", "-c", "user.email=test@example.com"])
        .args(arguments)
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .env("GIT_CONFIG_SYSTEM", "/dev/null")
        .stdout(Stdio::null())
        .status()
        .unwrap();
    assert!(status.success());
}

/// Fills a folder with files, two of them with hostile names, and with links that lead in and out of it.
fn fill(folder: &Path) {
    fs::create_dir_all(folder.join("src/deep")).unwrap();
    fs::create_dir_all(folder.join("node_modules")).unwrap();
    let outside = folder.with_file_name("outside");
    fs::create_dir_all(&outside).unwrap();
    fs::write(outside.join("secret.txt"), "").unwrap();
    for name in [
        "README.md",
        "src/deep/list.ts",
        "<img src=x onerror=alert(1)>.md",
        "two\nlines.txt",
        "ignored.log",
        "node_modules/package.js",
    ] {
        fs::write(folder.join(name), "").unwrap();
    }
    symlink("README.md", folder.join("inside-link.md")).unwrap();
    symlink("../outside/secret.txt", folder.join("outside-link.txt")).unwrap();
    symlink("../outside", folder.join("outside-folder")).unwrap();
}

const LISTED: [&str; 5] = [
    "<img src=x onerror=alert(1)>.md",
    "README.md",
    "inside-link.md",
    "src/deep/list.ts",
    "two\nlines.txt",
];

#[test]
fn a_repo_lists_its_files_without_the_ignored_ones_and_no_link_out_of_it() {
    let mut desk = Desk::open();
    let folder = desk.helper.parent.path().join("repo");
    fill(&folder);
    git(&folder, &["init", "--quiet"]);
    fs::write(folder.join(".gitignore"), "*.log\nnode_modules\n").unwrap();
    fs::write(folder.join("deleted.txt"), "").unwrap();
    git(&folder, &["add", "deleted.txt", "README.md"]);
    fs::remove_file(folder.join("deleted.txt")).unwrap();
    // A program that the repo's settings name for `git` to start.
    let trap = folder.join(".git/trap");
    fs::write(&trap, "#!/bin/sh\ntouch \"$(dirname \"$0\")/sprung\"\n").unwrap();
    fs::set_permissions(&trap, fs::Permissions::from_mode(0o755)).unwrap();
    git(
        &folder,
        &["config", "core.fsmonitor", &trap.display().to_string()],
    );

    let files = desk
        .client
        .result("folder.files", json!({ "folder": folder }));
    let mut expected = vec![".gitignore"];
    expected.extend(LISTED);
    assert_eq!(files, json!({ "files": expected, "more": false }));
    assert!(!folder.join(".git/sprung").exists());

    let inside = desk
        .client
        .result("folder.files", json!({ "folder": folder.join("src") }));
    assert_eq!(inside["files"], json!(["deep/list.ts"]));
    desk.close();
}

#[test]
fn a_folder_that_is_no_repo_lists_what_is_in_it() {
    let mut desk = Desk::open();
    let folder = desk.helper.parent.path().join("plain");
    fill(&folder);
    fs::create_dir(folder.join(".cache")).unwrap();
    fs::write(folder.join(".cache/junk"), "").unwrap();
    let files = desk
        .client
        .result("folder.files", json!({ "folder": folder }));
    let mut expected = LISTED.to_vec();
    expected.insert(2, "ignored.log");
    assert_eq!(files["files"], json!(expected));

    for missing in ["/no/such/folder", "plain", "../plain", ""] {
        let params = json!({ "folder": missing });
        let refused = desk.client.ask("folder.files", params);
        assert_eq!(error_code(&refused), "folder_missing", "{missing}");
    }
    desk.close();
}

#[test]
fn chats_in_one_repo_share_a_project_and_a_chat_outside_any_has_none() {
    let mut desk = Desk::open();
    let script = json!({ "prompts": { "Hello": [ends()] } });
    let parent = desk.helper.parent.path().to_path_buf();
    let start = |desk: &mut Desk, folder: &Path| {
        fs::create_dir_all(folder).unwrap();
        fs::write(folder.join("fake-agent.json"), script.to_string()).unwrap();
        let params = json!({ "folder": folder, "agent": "claude", "text": "Hello" });
        let (reply, rows) = desk.client.ask_and_hear("chat.start", params);
        let id = reply["result"]["chat_id"].as_str().unwrap().to_string();
        desk.wait_until(|desk| desk.statuses(&id) == ["ended"]);
        let tables: Vec<Value> = rows.iter().map(|row| row["table"].clone()).collect();
        (desk.chat(&id)["project_id"].clone(), tables)
    };
    let clone = |name: &str, remote: &str| {
        let folder = parent.join(name);
        fs::create_dir_all(&folder).unwrap();
        git(&folder, &["init", "--quiet"]);
        git(&folder, &["remote", "add", "origin", remote]);
        folder
    };

    let first = clone("first", "https://me:a-token@example.com/team/lists.git");
    let (project, tables) = start(&mut desk, &first);
    // A client has the project before the chat that names it.
    assert_eq!(tables[..2], ["project", "chat"]);
    let copy = clone("copy", "git@example.com:team/lists.git");
    assert_eq!(start(&mut desk, &copy.join("src")).0, project);
    let (outside, _) = start(&mut desk, &parent.join("plain"));
    assert_eq!(outside, Value::Null);

    let projects = desk.listed("project");
    assert_eq!(projects.len(), 1);
    assert_eq!(projects[0]["id"], project);
    assert_eq!(projects[0]["name"], "lists");
    // No token goes in the row.
    assert_eq!(projects[0]["remote"], "example.com/team/lists");
    assert_eq!(projects[0]["path"], json!(first.canonicalize().unwrap()));
    desk.close();
}

#[test]
fn a_repo_with_no_remote_is_one_project_for_all_its_working_copies() {
    let mut desk = Desk::open();
    let script = json!({ "prompts": { "Hello": [ends()] } });
    let repo = desk.folder("repo", &script);
    git(&repo, &["init", "--quiet"]);
    git(&repo, &["add", "--all"]);
    git(&repo, &["commit", "--quiet", "--message", "start"]);
    git(&repo, &["worktree", "add", "--quiet", "../second"]);
    let mut projects = Vec::new();
    for folder in [repo.clone(), repo.with_file_name("second")] {
        let params = json!({ "folder": folder, "agent": "claude", "text": "Hello" });
        let id = desk.client.result("chat.start", params)["chat_id"]
            .as_str()
            .unwrap()
            .to_string();
        desk.wait_until(|desk| desk.statuses(&id) == ["ended"]);
        projects.push(desk.chat(&id)["project_id"].clone());
    }
    assert!(projects[0].is_string());
    assert_eq!(projects[0], projects[1]);
    assert_eq!(desk.listed("project")[0]["name"], "repo");
    desk.close();
}
