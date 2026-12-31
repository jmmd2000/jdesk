//! What a folder may make an agent run, and what a client can ask of a folder.

// The lint allows `unwrap` in tests, but it can't tell that the helper functions here are test code.
#![allow(clippy::unwrap_used)]

#[path = "common/agent.rs"]
mod agent;
#[path = "common/browser.rs"]
mod browser;
mod common;

use std::fs;
use std::path::Path;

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
    let inspect = json!({ "folder": folder, "agent": "claude" });
    let listed = desk.client.result("folder.inspect", inspect)["listed"].clone();
    let trust = json!({ "folder": folder, "agent": "claude", "listed": listed });
    desk.client.result("folder.trust", trust);
    let start = json!({ "folder": folder, "agent": "codex", "text": "Hello" });
    let refused = desk.client.ask("chat.start", start);
    assert_eq!(error_code(&refused), "folder_not_trusted");
    desk.close();
}
