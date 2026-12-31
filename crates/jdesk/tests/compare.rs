//! One prompt for several agents, each in a chat of its own.

// The lint allows `unwrap` in tests, but it can't tell that the helper functions here are test code.
#![allow(clippy::unwrap_used)]

#[path = "common/agent.rs"]
mod agent;
#[path = "common/browser.rs"]
mod browser;
mod common;

use agent::{Desk, ends, says};
use serde_json::{Value, json};

fn script() -> Value {
    json!({ "prompts": {
        "How deep?": [says("Two metres."), ends()],
        "Wait": ["wait_for_cancel", ends()],
    }})
}

fn code(reply: &Value) -> &str {
    reply["error"]["data"]["code"].as_str().unwrap_or("none")
}

#[test]
fn every_choice_gets_the_prompt_in_a_chat_of_its_own() {
    let mut desk = Desk::open();
    let folder = desk.folder("pond", &script());
    let compare = json!({
        "folder": folder, "text": "How deep?", "group_id": "6b1f8c0e-52d4-4c39-8a77-1d2e3f405162",
        "choices": [{ "agent": "codex", "model": "large" }, { "agent": "claude" }, { "agent": "codex", "effort": "high" }],
    });
    let started = desk.client.result("chat.compare", compare.clone());
    let ids: Vec<String> = started["chat_ids"]
        .as_array()
        .unwrap()
        .iter()
        .map(|id| id.as_str().unwrap().to_string())
        .collect();
    assert_eq!(ids.len(), 3);
    let mut used = Vec::new();
    for id in &ids {
        desk.wait_until(|desk| desk.statuses(id) == ["ended"]);
        assert_eq!(desk.messages(id), ["user: How deep?", "agent: Two metres."]);
        let chat = desk.chat(id);
        assert_eq!(chat["group_id"], started["group_id"]);
        // It is a chat like any other.
        assert_eq!(chat["child"], Value::Null);
        used.push(json!([chat["agent"], chat["model"], chat["effort"]]));
    }
    assert_eq!(
        used,
        [
            json!(["codex", "large", "low"]),
            json!(["claude", "small", "low"]),
            json!(["codex", "small", "high"]),
        ]
    );
    assert_eq!(desk.client.result("chat.compare", compare), started);
    assert_eq!(desk.listed("chat").len(), 3);
    desk.close();
}

#[test]
fn a_comparison_that_can_not_start_whole_makes_no_chat() {
    let home = tempfile::tempdir().unwrap();
    let mut desk = Desk::open_with_script(home.path(), &script(), "2");
    let folder = desk.folder("pond", &script());
    let compare =
        |choices: Value| json!({ "folder": folder, "text": "How deep?", "choices": choices });
    let two = json!([{ "agent": "codex" }, { "agent": "claude" }]);
    for (choices, expected) in [
        (json!([{ "agent": "codex" }]), "bad_params"),
        (
            json!([{ "agent": "codex" }, { "agent": "claude" }, { "agent": "claude" }]),
            "live_limit",
        ),
    ] {
        let refused = desk.client.ask("chat.compare", compare(choices));
        assert_eq!(code(&refused), expected);
    }

    let id = desk.start_chat(&script(), "Wait");
    desk.wait_until(|desk| desk.statuses(&id) == ["running"]);
    let refused = desk.client.ask("chat.compare", compare(two));
    assert_eq!(code(&refused), "live_limit");
    let message = refused["error"]["message"].as_str().unwrap();
    assert!(message.contains("1 of the 2"), "{message}");
    // Claude has told of its models by now, and none has this name.
    let unknown = json!([{ "agent": "codex" }, { "agent": "claude", "model": "huge" }]);
    let refused = desk.client.ask("chat.compare", compare(unknown));
    assert_eq!(code(&refused), "bad_params");
    assert_eq!(desk.listed("chat").len(), 1);
    desk.close();
}
