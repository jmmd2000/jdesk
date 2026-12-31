//! A question that an agent asks with a tool of its own, and that stands when its turn is over.

// The lint allows `unwrap` in tests, but it can't tell that the helper functions here are test code.
#![allow(clippy::unwrap_used)]

#[path = "common/agent.rs"]
mod agent;
#[path = "common/browser.rs"]
mod browser;
mod common;

use agent::{Desk, ends, says};
use serde_json::{Value, json};

/// The tool call that asks. The agent never tells of its end.
fn asks(id: &str, args: Value) -> Value {
    json!({ "update": {
        "sessionUpdate": "tool_call", "toolCallId": id, "name": "ask_question", "args": args,
        "title": "Run ask_question", "kind": "other", "status": "pending", "rawInput": args,
    }})
}

fn script() -> Value {
    let bed = json!({ "questions": [{
        "question": "Which bed comes first?", "options": ["(Recommended) South", "North"], "is_multi_select": false,
    }]});
    json!({ "prompts": {
        "Plan the garden": [asks("call-1", bed), says("Which bed comes first? South or North."), ends()],
        "Plan badly": [asks("call-2", json!({ "questions": "none" })), says("Hm."), ends()],
        "Which bed comes first? South": [says("South it is."), ends()],
        "Dig": [says("Dug."), ends()],
    }})
}

fn sleepy_desk() -> Desk {
    Desk::open_with(vec![("JDESK_IDLE_MINUTES", "0.02".to_string())])
}

/// Starts a chat whose turn asks and is over.
fn asked(desk: &mut Desk) -> (String, Value) {
    let id = desk.start_chat_with("antigravity", &script(), "Plan the garden");
    desk.wait_until(|desk| desk.statuses(&id) == ["ended"]);
    let question = desk.rows(&id, "question").remove(0);
    (id, question["id"].clone())
}

fn accept(question_id: &Value, value: &str) -> Value {
    let answer = json!({ "action": "accept", "content": { "question_0": value } });
    json!({ "id": question_id, "answer": answer })
}

#[test]
fn a_question_waits_through_a_sleep_and_a_restart_and_its_answer_is_the_next_prompt() {
    let mut desk = sleepy_desk();
    let (id, question_id) = asked(&mut desk);
    desk.wait_for_state(&id, "question");
    assert_eq!(desk.rows(&id, "tool_call"), Vec::<Value>::new());
    desk.wait_until(|desk| desk.scopes().is_empty());
    assert_eq!(desk.chat(&id)["state"], "question");
    desk.helper.restart();
    desk.client = desk.helper.connect();
    assert_eq!(desk.chat(&id)["state"], "question");
    let listed = desk.listed("question");
    assert_eq!(listed.len(), 1);
    assert_eq!(listed[0]["answered_at"], Value::Null);

    let answer = accept(&question_id, "South");
    desk.client.result("question.answer", answer.clone());
    let again = desk.client.ask("question.answer", answer);
    assert_eq!(again["error"]["data"]["code"], "already_answered");
    desk.wait_until(|desk| desk.statuses(&id) == ["ended", "ended"]);
    assert_eq!(desk.messages(&id).last().unwrap(), "agent: South it is.");
    let kinds: Vec<Value> = desk
        .rows(&id, "turn")
        .iter()
        .map(|turn| turn["kind"].clone())
        .collect();
    assert_eq!(kinds, ["prompt", "answer"]);
    let question = desk.rows(&id, "question").remove(0);
    assert_eq!(question["answer"]["content"]["question_0"], "South");
    assert_eq!(desk.chat(&id)["state"], "idle");
    desk.close();
}

#[test]
fn a_typed_message_or_a_stop_closes_the_question_and_sends_nothing_else() {
    let mut desk = Desk::open();
    let (id, _) = asked(&mut desk);
    // A chat that waits for an answer is not put away.
    let refused = desk
        .client
        .ask("chat.archive", json!({ "chat_id": id, "archived": true }));
    assert_eq!(refused["error"]["data"]["code"], "turn_running");
    desk.client
        .result("chat.prompt", json!({ "chat_id": id, "text": "Dig" }));
    desk.wait_until(|desk| desk.statuses(&id) == ["ended", "ended"]);
    assert_eq!(desk.rows(&id, "question")[0]["answer"], "cancelled");

    let (other, _) = asked(&mut desk);
    let stop = json!({ "chat_id": other, "turn_id": null });
    desk.client.result("chat.cancel", stop.clone());
    let chat = desk.chat(&other);
    assert_eq!(
        (&chat["state"], &chat["queue"]),
        (&json!("idle"), &json!([]))
    );
    assert_eq!(desk.rows(&other, "question")[0]["answer"], "cancelled");
    let refused = desk.client.ask("chat.cancel", stop);
    assert_eq!(refused["error"]["data"]["code"], "not_running");
    assert_eq!(desk.statuses(&other), ["ended"]);
    desk.close();
}

#[test]
fn a_call_that_never_ends_does_not_keep_the_chat_awake() {
    let mut desk = sleepy_desk();
    let id = desk.start_chat_with("antigravity", &script(), "Plan badly");
    desk.wait_until(|desk| desk.statuses(&id) == ["ended"]);
    assert_eq!(desk.chat(&id)["state"], "idle");
    desk.wait_until(|desk| desk.scopes().is_empty());
    // The agent can be gone a moment before its rows say so.
    desk.wait_until(|desk| desk.rows(&id, "tool_call")[0]["status"] == "cut_short");
    desk.close();
}
