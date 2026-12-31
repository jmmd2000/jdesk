//! Messages that are sent while the agent works, and go into the turn that runs.

// The lint allows `unwrap` in tests, but it can't tell that the helper functions here are test code.
#![allow(clippy::unwrap_used)]

#[path = "common/agent.rs"]
mod agent;
#[path = "common/browser.rs"]
mod browser;
mod common;

use std::thread;
use std::time::Duration;

use agent::{Desk, ends, says};
use serde_json::{Value, json};

const MESSAGE_ID: &str = "0b6b3a52-3c0e-4c5e-9a43-7f0f5d1c2a10";
const NOTES: &[u8] = b"Oak, ash and elm.";

fn says_as(id: &str, text: &str) -> Value {
    let mut step = says(text);
    step["update"]["messageId"] = json!(id);
    step
}

fn tool(update: &str, status: &str) -> Value {
    json!({ "update": { "sessionUpdate": update, "toolCallId": "count", "title": "Count", "status": status } })
}

/// A turn that calls a tool, and goes on once it has been given a message.
fn working(messages: &str) -> Value {
    json!({ "messages": messages, "prompts": {
        "Count": [
            says_as("a", "I will count."),
            tool("tool_call", "in_progress"),
            "wait_for_message",
            { "wait": 300 },
            tool("tool_call_update", "completed"),
            says_as("b", "Four, with the elm."),
            ends(),
        ],
        "Slowly": [says_as("a", "Slowly."), { "wait": 1500 }, ends()],
        "Also the elm": [says("The elm too."), ends()],
        "/tidy": [says("Tidy."), ends()],
    }})
}

fn send(desk: &mut Desk, id: &str, message: Value) {
    let mut params = message;
    params["chat_id"] = json!(id);
    params["into_turn"] = json!(true);
    desk.client.result("chat.prompt", params);
}

fn wait_for_first_words(desk: &mut Desk, id: &str) {
    desk.wait_until(|desk| desk.messages(id).len() == 2);
}

/// What stands in the thread, in order: each message, and the place of each tool call.
fn thread_of(desk: &mut Desk, id: &str) -> Vec<String> {
    let mut items: Vec<(i64, String)> = Vec::new();
    for message in desk.rows(id, "message") {
        let position = message["position"].as_i64().unwrap();
        items.push((position, message["text"].as_str().unwrap().to_string()));
    }
    for call in desk.rows(id, "tool_call") {
        items.push((call["position"].as_i64().unwrap(), "(tool)".to_string()));
    }
    items.sort();
    items.into_iter().map(|(_, text)| text).collect()
}

#[test]
fn a_message_stands_where_the_agent_took_it_once_and_after_a_rebuild_too() {
    let mut desk = Desk::open();
    let sign_in = desk.helper.sign_in();
    let uploaded = desk.helper.upload(&sign_in, NOTES);
    let hash = serde_json::from_str::<Value>(&uploaded.body).unwrap()["hash"].clone();
    let id = desk.start_chat(&working("taken"), "Count");
    wait_for_first_words(&mut desk, &id);

    let notes = json!({ "hash": hash, "name": "trees.txt", "mime_type": "text/plain", "size": 1 });
    let message =
        json!({ "text": "Also the elm", "prompt_id": MESSAGE_ID, "attachments": [notes] });
    send(&mut desk, &id, message.clone());
    assert_eq!(desk.waiting(&id)[0]["goes_in"], true);
    desk.wait_for_state(&id, "idle");
    // The connection was lost before the reply, for all that the client knows.
    send(&mut desk, &id, message);

    let expected = [
        "Count",
        "I will count.",
        "(tool)",
        "Also the elm",
        "Four, with the elm.",
    ];
    assert_eq!(thread_of(&mut desk, &id), expected);
    assert_eq!(desk.statuses(&id), ["ended"]);
    assert_eq!(desk.waiting(&id), Vec::<Value>::new());
    assert!(desk.trace_has(&id, "to_agent", "Oak, ash and elm."));
    let row = desk.rows(&id, "message")[2].clone();
    assert_eq!(row["attachments"][0]["name"], "trees.txt");

    let mut rebuild = common::command(&desk.helper.data());
    let output = rebuild.args(["rebuild", &id]).output().unwrap();
    assert!(output.status.success(), "{output:?}");
    assert_eq!(thread_of(&mut desk, &id), expected);
    let again = desk.rows(&id, "message")[2].clone();
    assert_eq!(again["attachments"], row["attachments"]);
    desk.close();
}

#[test]
fn a_message_that_the_agent_refuses_is_the_next_prompt() {
    let mut desk = Desk::open();
    let id = desk.start_chat(&working("refused"), "Slowly");
    wait_for_first_words(&mut desk, &id);
    send(&mut desk, &id, json!({ "text": "Also the elm" }));
    desk.wait_until(|desk| desk.statuses(&id) == ["ended", "ended"]);
    let expected = ["Slowly", "Slowly.", "Also the elm", "The elm too."];
    assert_eq!(thread_of(&mut desk, &id), expected);
    desk.close();
}

#[test]
fn a_command_waits_for_the_turn() {
    let mut desk = Desk::open();
    let id = desk.start_chat(&working("taken"), "Slowly");
    wait_for_first_words(&mut desk, &id);
    send(&mut desk, &id, json!({ "text": "/tidy" }));
    assert_eq!(desk.waiting(&id)[0]["goes_in"], false);
    desk.wait_until(|desk| desk.statuses(&id) == ["ended", "ended"]);
    assert!(!desk.trace_has(&id, "to_agent", "steering"));
    desk.close();
}

#[test]
fn a_message_that_was_not_taken_when_the_helper_crashed_waits_for_the_user() {
    let mut desk = Desk::open();
    let script = json!({ "messages": "taken", "prompts": {
        "Count": [says_as("a", "I will count."), "wait_for_cancel", ends()],
        "Also the elm": [says("The elm too."), ends()],
    }});
    let id = desk.start_chat(&script, "Count");
    wait_for_first_words(&mut desk, &id);
    send(&mut desk, &id, json!({ "text": "Also the elm" }));
    desk.wait_until(|desk| desk.trace_has(&id, "from_agent", "injected"));
    // The text of a reply is saved four times a second.
    thread::sleep(Duration::from_millis(500));

    desk.helper.kill();
    desk.helper.run();
    desk.client = desk.helper.connect();
    let chat = desk.wait_for_chat(&id, |chat| chat["queue_held"] == true);
    assert_eq!(chat["queue"][0]["goes_in"], false);
    assert_eq!(desk.messages(&id).len(), 2);

    let release = json!({ "chat_id": id });
    desk.client.result("chat.releaseQueue", release);
    desk.wait_until(|desk| desk.statuses(&id) == ["cut_short", "ended"]);
    let expected = ["Count", "I will count.", "Also the elm", "The elm too."];
    assert_eq!(thread_of(&mut desk, &id), expected);
    desk.close();
}

/// The first turn is a command, which goes without the introduction.
#[test]
fn a_message_brings_the_introduction_to_a_session_that_lacks_it() {
    let mut desk = Desk::open_with(vec![("JDESK_IDLE_MINUTES", "0.02".to_string())]);
    let script = json!({ "messages": "taken", "prompts": {
        "Hello": [says("Hello."), ends()],
        "/tidy": [says_as("a", "Tidy."), "wait_for_message", "wait_for_message", says_as("b", "Both."), ends()],
    }});
    let id = desk.start_chat(&script, "Hello");
    desk.wait_until(|desk| desk.statuses(&id) == ["ended"]);
    desk.wait_until(|desk| desk.scopes().is_empty());
    let segment = desk.listed("segment")[0]["id"].clone();
    let older = json!({ "introduction": "older" });
    desk.helper
        .write(&[json!({ "table": "segment", "id": segment, "fields": older })]);

    send(&mut desk, &id, json!({ "text": "/tidy" }));
    desk.wait_until(|desk| desk.messages(&id).len() == 4);
    for text in ["One", "Two"] {
        send(&mut desk, &id, json!({ "text": text }));
    }
    desk.wait_until(|desk| desk.statuses(&id) == ["ended", "ended"]);
    let expected = ["Hello", "Hello.", "/tidy", "Tidy.", "One", "Two", "Both."];
    assert_eq!(thread_of(&mut desk, &id), expected);
    let told: Vec<String> = desk
        .trace(&id)
        .into_iter()
        .filter(|line| line.starts_with("to_agent") && line.contains("<system-reminder>"))
        .collect();
    assert_eq!(told.len(), 1);
    assert!(told[0].contains("steering") && told[0].contains("One"));
    let known: String = desk
        .database()
        .query_row("SELECT introduction FROM segment", [], |row| row.get(0))
        .unwrap();
    assert_ne!(known, "older");
    desk.close();
}
