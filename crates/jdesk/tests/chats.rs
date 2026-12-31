//! Runs chats against the fake agent, through the API of a running helper.

// The lint allows `unwrap` in tests, but it can't tell that the helper functions here are test code.
#![allow(clippy::unwrap_used)]

#[path = "common/agent.rs"]
mod agent;
#[path = "common/browser.rs"]
mod browser;
mod common;

use agent::{Desk, says};
use serde_json::{Value, json};

#[test]
fn a_reply_arrives_word_by_word_and_is_kept() {
    let mut desk = Desk::open();
    let script = json!({ "prompts": { "Count": [
        says("One "), { "wait": 400 }, says("two "), says("three."),
        { "end": { "stopReason": "end_turn", "usage": { "totalTokens": 12 } } },
    ]}});
    let id = desk.start_chat(&script, "Count");

    let mut row_text: Option<String> = None;
    let mut streamed = Vec::new();
    loop {
        let message = desk.client.next().unwrap();
        let params = &message["params"];
        if message["method"] == "stream" {
            // The row came first.
            assert!(row_text.is_some());
            streamed.push((params["offset"].clone(), params["text"].clone()));
        }
        for row in params["rows"].as_array().unwrap_or(&Vec::new()) {
            let reply = &row["row"];
            if row["table"] == "message" && reply["role"] == "agent" {
                row_text = Some(reply["text"].as_str().unwrap().to_string());
            }
        }
        let has_ended = |row: &Value| row["table"] == "turn" && row["row"]["status"] == "ended";
        if params["rows"]
            .as_array()
            .is_some_and(|rows| rows.iter().any(has_ended))
        {
            break;
        }
    }
    let expected = [(0, "One "), (4, "two "), (8, "three.")];
    assert_eq!(
        streamed,
        expected.map(|(offset, text)| (json!(offset), json!(text)))
    );

    desk.wait_for_state(&id, "idle");
    assert_eq!(desk.messages(&id), ["user: Count", "agent: One two three."]);
    let usage = &desk.rows(&id, "usage")[0];
    assert_eq!(usage["tokens"]["total"]["totalTokens"], 12);
    let segment = &desk.related("segment")[0];
    assert_eq!(segment["adapter_version"], "0.1.0");
    assert!(
        segment["session_id"]
            .as_str()
            .unwrap()
            .starts_with("session-")
    );

    // Each line is there, in both directions, and so is what the helper did by itself.
    for (direction, text) in [
        ("to_agent", "\"method\":\"initialize\""),
        (
            "to_agent",
            "\"fs\":{\"readTextFile\":false,\"writeTextFile\":false},\"terminal\":false",
        ),
        ("to_agent", "\"modeId\":\"default\""),
        ("from_agent", "three."),
        ("helper", "StartAsked"),
        ("helper", "PromptSubmitted"),
    ] {
        assert!(desk.trace_has(&id, direction, text), "{direction} {text}");
    }
    desk.close();
}
