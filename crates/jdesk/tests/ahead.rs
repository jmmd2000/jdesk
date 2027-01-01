//! Agents that start while the user types, before there is a prompt.

// The lint allows `unwrap` in tests, but it can't tell that the helper functions here are test code.
#![allow(clippy::unwrap_used)]

#[path = "common/agent.rs"]
mod agent;
#[path = "common/browser.rs"]
mod browser;
mod common;

use std::fs;
use std::path::Path;

use agent::{Desk, ends, rows_of, says};
use serde_json::{Value, json};

/// A helper that puts a chat to sleep after `idle` minutes. `home` keeps the list of the sessions that its agents opened.
fn desk(home: &Path, idle: &str, limit: &str) -> Desk {
    Desk::open_with(vec![
        ("FAKE_AGENT_HOME", home.display().to_string()),
        ("JDESK_IDLE_MINUTES", idle.to_string()),
        ("JDESK_LIVE_LIMIT", limit.to_string()),
    ])
}

/// How often the chat has asked its agent for this.
fn asked(desk: &Desk, id: &str, method: &str) -> usize {
    let lines = desk.trace(id);
    let is_it = |line: &&String| line.starts_with("to_agent") && line.contains(method);
    lines.iter().filter(is_it).count()
}

fn opened(home: &Path) -> usize {
    let sessions = fs::read_to_string(home.join("sessions.txt")).unwrap_or_default();
    sessions.lines().count()
}

fn script() -> Value {
    json!({ "prompts": {
        "First": [says("One."), ends()],
        "Second": [says("Two."), ends()],
        "Wait": ["wait_for_cancel", ends()],
    }})
}

fn code(reply: &Value) -> &str {
    reply["error"]["data"]["code"].as_str().unwrap()
}

#[test]
fn a_chat_that_sleeps_wakes_ahead_unseen_and_its_prompt_uses_that_agent() {
    let home = tempfile::tempdir().unwrap();
    let mut desk = desk(home.path(), "0.05", "5");
    let id = desk.start_chat(&script(), "First");
    desk.wait_until(|desk| desk.scopes().is_empty());
    let before = desk.chat(&id);

    let wake = json!({ "chat_id": id });
    desk.client.result("chat.wake", wake.clone());
    let awake = desk.chat(&id);
    assert_eq!(
        (&awake["state"], &awake["activity_change"]),
        (&json!("idle"), &before["activity_change"])
    );
    desk.wait_until(|desk| asked(desk, &id, "session/resume") == 1);
    let params = json!({ "chat_id": id, "text": "Second" });
    desk.client.result("chat.prompt", params);
    desk.wait_until(|desk| desk.statuses(&id).len() == 2);
    desk.wait_for_state(&id, "idle");
    assert_eq!(desk.messages(&id)[2..], ["user: Second", "agent: Two."]);
    assert_eq!(asked(&desk, &id, "session/resume"), 1);

    // It goes to sleep again when no prompt comes.
    desk.wait_until(|desk| desk.scopes().is_empty());
    desk.client.result("chat.wake", wake);
    desk.wait_until(|desk| asked(desk, &id, "session/resume") == 2);
    desk.wait_until(|desk| desk.scopes().is_empty());
    assert_eq!(desk.statuses(&id).len(), 2);
    desk.close();
}

#[test]
fn a_new_chat_uses_the_agent_that_was_prepared_with_the_same_choices() {
    let home = tempfile::tempdir().unwrap();
    let mut desk = desk(home.path(), "20", "5");
    let folder = desk.folder("work", &script());
    let prepare = |mode: &str| json!({ "folder": folder, "agent": "claude", "mode": mode });
    desk.client.result("chat.prepare", prepare("default"));
    desk.client.result("chat.prepare", prepare("default"));
    assert_eq!(desk.listed("chat"), Vec::<Value>::new());
    desk.wait_until(|_| opened(home.path()) == 1);

    let start =
        |mode: &str| json!({ "folder": folder, "agent": "claude", "mode": mode, "text": "First" });
    let started = desk.client.result("chat.start", start("default"));
    let id = started["chat_id"].as_str().unwrap().to_string();
    desk.wait_until(|desk| desk.statuses(&id) == ["ended"]);
    assert_eq!(desk.messages(&id), ["user: First", "agent: One."]);
    assert_eq!(asked(&desk, &id, "session/new"), 1);
    let traces = desk.helper.data().join("trace");
    assert_eq!(fs::read_dir(traces).unwrap().count(), 1);

    // Another choice makes another agent, and the one that was prepared goes with its chat.
    desk.client.result("chat.prepare", prepare("default"));
    desk.client.result("chat.prepare", prepare("plan"));
    desk.wait_until(|desk| desk.scopes().len() == 2);
    let started = desk.client.result("chat.start", start("plan"));
    let planned = started["chat_id"].as_str().unwrap().to_string();
    desk.wait_until(|desk| desk.statuses(&planned) == ["ended"]);
    assert_eq!(desk.chat(&planned)["mode"], "plan");
    assert_eq!(desk.listed("chat").len(), 2);
    desk.close();
}

#[test]
fn a_prepared_agent_that_gets_no_prompt_leaves_nothing() {
    let home = tempfile::tempdir().unwrap();
    let mut desk = desk(home.path(), "0.033", "5");
    let folder = desk.folder("work", &script());
    let prepare = json!({ "folder": folder, "agent": "claude" });
    desk.client.result("chat.prepare", prepare.clone());
    desk.wait_until(|_| opened(home.path()) == 1);
    let traces = desk.helper.data().join("trace");
    desk.wait_until(|_| fs::read_dir(&traces).unwrap().count() == 0);
    let changes = desk.client.result("changes.since", json!({ "change": 0 }));
    assert_eq!(rows_of(&changes, "chat"), Vec::<Value>::new());

    // One that a crash of the helper left goes at the next start.
    desk.client.result("chat.prepare", prepare);
    desk.wait_until(|_| opened(home.path()) == 2);
    desk.helper.kill();
    desk.helper.run();
    desk.client = desk.helper.connect();
    assert_eq!(fs::read_dir(&traces).unwrap().count(), 0);
    desk.close();
}

#[test]
fn an_agent_that_starts_ahead_takes_no_place_from_work_and_starts_in_no_folder_that_was_not_allowed()
 {
    let home = tempfile::tempdir().unwrap();
    let mut desk = desk(home.path(), "20", "1");
    let folder = desk.folder("work", &script());
    let prepare = json!({ "folder": folder, "agent": "claude" });
    desk.client.result("chat.prepare", prepare.clone());
    // A prompt elsewhere needs the only place.
    let id = desk.start_chat(&script(), "Wait");
    desk.wait_for_state(&id, "working");
    let refused = desk.client.ask("chat.prepare", prepare);
    assert_eq!(code(&refused), "live_limit");
    assert_eq!(desk.scopes().len(), 1);

    let runs = desk.folder("runs", &script());
    let servers = json!({ "mcpServers": { "notes": { "command": "notes-server" } } });
    fs::write(runs.join(".mcp.json"), servers.to_string()).unwrap();
    let refused = desk
        .client
        .ask("chat.prepare", json!({ "folder": runs, "agent": "claude" }));
    assert_eq!(code(&refused), "folder_not_trusted");
    desk.close();
}
