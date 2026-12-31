//! The set-up check, on made-up home folders.

// The lint allows `unwrap` in tests, but it can't tell that the helper functions here are test code.
#![allow(clippy::unwrap_used)]

#[path = "common/agent.rs"]
mod agent;
#[path = "common/browser.rs"]
mod browser;
mod common;

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use agent::Desk;
use serde_json::{Value, json};

/// No reply and no log may have it.
const SECRET: &str = "made-up-secret-4711";

fn write(home: &Path, path: &str, text: &str) {
    let file = home.join(path);
    fs::create_dir_all(file.parent().unwrap()).unwrap();
    fs::write(file, text).unwrap();
}

fn open(home: &Path) -> Desk {
    Desk::open_with(vec![("HOME", home.display().to_string())])
}

/// Every file below the folder, with its text.
fn files(folder: &Path) -> BTreeMap<PathBuf, String> {
    let mut found = BTreeMap::new();
    for entry in fs::read_dir(folder).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            found.extend(files(&path));
        } else {
            let text = fs::read_to_string(&path).unwrap();
            found.insert(path, text);
        }
    }
    found
}

fn server(name: &str) -> Value {
    json!({ "name": name, "from": "agent", "has_token": false })
}

#[test]
fn each_agent_tells_what_it_has_and_no_secret_leaves_its_files() {
    let folder = tempfile::tempdir().unwrap();
    let home = folder.path();
    write(home, ".claude/CLAUDE.md", "# Boats\n@~/notes/ropes.md\n");
    write(home, "notes/ropes.md", "Coil every rope.\n");
    write(home, ".codex/AGENTS.md", "# Boats\n\nCoil every rope.\n");
    write(home, ".gemini/AGENTS.md", "# Boats\n");

    for skill in [
        ".claude/skills/fold/SKILL.md",
        ".agents/skills/fold/SKILL.md",
        ".gemini/skills/light/SKILL.md",
        ".agents/skills/no-skill/notes.md",
    ] {
        write(home, skill, "Made up.");
    }

    let settings = json!({
        "env": { "TIDE_TOKEN": SECRET },
        "hooks": { "PreToolUse": [{
            "matcher": "Bash",
            "hooks": [{ "type": "command", "command": "sh \"$HOME/.claude/hooks/look.sh\"" }],
        }] },
    });
    write(home, ".claude/settings.json", &settings.to_string());
    write(
        home,
        ".claude/hooks/look.sh",
        "case $(cat) in *push*) exit 2 ;; esac",
    );
    write(
        home,
        ".codex/rules/own.rules",
        "prefix_rule(pattern=[\"git\", \"push\"], decision=\"prompt\")",
    );

    let claude = json!({
        "mcpServers": {
            "tides": { "type": "http", "url": "https://example.com/mcp", "headers": { "Authorization": SECRET } },
            "bells": { "command": "bells", "env": { "BELL_TOKEN": SECRET } },
        },
        "projects": { "/work": { "mcpServers": { "ropes": { "command": "ropes" } } } },
    });
    write(home, ".claude.json", &claude.to_string());
    let codex = format!("[mcp_servers.tides]\ncommand = \"tides\"\nenv = {{ A = \"{SECRET}\" }}");
    write(home, ".codex/config.toml", &codex);
    let broken = format!("{{ \"mcpServers\": {{ \"tides\": \"{SECRET}\" ");
    write(home, ".gemini/config/mcp_config.json", &broken);

    let mut desk = open(home);
    // The login shell can write a file of its own when the helper starts.
    let before = files(home);
    let reply = desk.client.result("setup.get", json!({}));
    assert_eq!(
        reply["agents"],
        json!([
            {
                "agent": "claude",
                "instructions": { "path": "~/.claude/CLAUDE.md", "state": "ok" },
                "skills": ["fold"],
                "servers": [server("bells"), server("tides")],
                "has_push_guard": true,
            },
            {
                "agent": "codex",
                "instructions": { "path": "~/.codex/AGENTS.md", "state": "ok" },
                "skills": ["fold"],
                "servers": [server("tides")],
                "has_push_guard": true,
            },
            {
                "agent": "antigravity",
                "instructions": { "path": "~/.gemini/AGENTS.md", "state": "differs" },
                "skills": ["fold", "light"],
                "servers": [],
                "has_push_guard": false,
            },
        ])
    );

    // A server of jdesk's own list reaches the agents that lack it.
    let headers = json!([{ "name": "Authorization", "value": SECRET, "is_secret": true }]);
    let listed = json!({
        "id": "7c0f2b1e-9a35-4d5c-8f60-2b7d1c9e4a01",
        "name": "bells",
        "is_on": true,
        "connection": { "kind": "http", "address": "https://example.com/bells", "headers": headers },
    });
    desk.client
        .result("servers.save", json!({ "server": listed }));
    let reply = desk.client.result("setup.get", json!({}));
    let servers: Vec<&Value> = (0..3)
        .map(|agent| &reply["agents"][agent]["servers"])
        .collect();
    let handed = json!({ "name": "bells", "from": "jdesk", "has_token": true });
    assert_eq!(servers[0], &json!([server("bells"), server("tides")]));
    assert_eq!(servers[1], &json!([server("tides"), handed]));
    assert_eq!(servers[2], &json!([handed]));
    assert_eq!(files(home), before);
    let log = desk.close_and_read_log();
    assert!(log.contains("could not read the MCP servers in ~/.gemini/config/mcp_config.json"));
    assert!(!log.contains(SECRET), "{log}");
}

#[test]
fn an_agent_with_nothing_set_up_lacks_everything() {
    let home = tempfile::tempdir().unwrap();
    // The script that this hook names is gone, so the hook stops nothing.
    let hooks = json!([{ "hooks": [{ "command": "~/hooks/push-guard.sh" }] }]);
    let settings = json!({ "hooks": { "PreToolUse": hooks } });
    write(home.path(), ".claude/settings.json", &settings.to_string());

    let mut desk = open(home.path());
    let reply = desk.client.result("setup.get", json!({}));
    let empty = |agent: &str, path: &str| {
        json!({
            "agent": agent,
            "instructions": { "path": path, "state": "missing" },
            "skills": [],
            "servers": [],
            "has_push_guard": false,
        })
    };
    assert_eq!(
        reply["agents"],
        json!([
            empty("claude", "~/.claude/CLAUDE.md"),
            empty("codex", "~/.codex/AGENTS.md"),
            empty("antigravity", "~/.gemini/GEMINI.md"),
        ])
    );
    desk.close();
}
