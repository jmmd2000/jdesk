//! Handing a chat over to another agent.

// The lint allows `unwrap` in tests, but it can't tell that the helper functions here are test code.
#![allow(clippy::unwrap_used)]

#[path = "common/agent.rs"]
mod agent;
#[path = "common/browser.rs"]
mod browser;
mod common;

use agent::{Desk, ends, says};
use jdesk_core::note::NOTE_PROMPT;
use serde_json::{Value, json};

fn script() -> Value {
    json!({ "prompts": {
        "Count": [says("Twelve. JAR_TOKEN=abc123 is set."), ends()],
        "Label": [says("Labelled."), ends()],
        "Wait": ["wait_for_cancel", ends()],
        NOTE_PROMPT: [says("## Done\nTwelve jars."), ends()],
    }})
}

fn code(reply: &Value) -> &str {
    reply["error"]["data"]["code"].as_str().unwrap_or("none")
}

/// A chat with Claude that has had one turn.
fn counted(desk: &mut Desk) -> String {
    let id = desk.start_chat(&script(), "Count");
    desk.wait_for_state(&id, "idle");
    id
}

fn preview(desk: &mut Desk, id: &str, agent: &str) -> Value {
    let to = json!({ "chat_id": id, "agent": agent, "model": "large" });
    desk.client.result("chat.previewHandover", to)
}

fn hand_over(desk: &mut Desk, id: &str, agent: &str, preview: &Value) -> Value {
    let to = json!({ "chat_id": id, "agent": agent, "model": "large", "preview_id": preview["preview_id"] });
    desk.client.ask("chat.handover", to)
}

fn prompt(desk: &mut Desk, id: &str, text: &str) {
    let params = json!({ "chat_id": id, "text": text });
    desk.client.result("chat.prompt", params);
}

#[test]
fn the_text_that_was_shown_goes_to_the_new_agent_with_the_next_prompt() {
    let mut desk = Desk::open();
    let id = counted(&mut desk);
    desk.client.result("note.write", json!({ "chat_id": id }));
    desk.wait_until(|desk| desk.listed("note").len() == 1);
    desk.wait_for_state(&id, "idle");

    let shown = preview(&mut desk, &id, "codex");
    let text = shown["text"].as_str().unwrap();
    for part in [
        "## Done\nTwelve jars.",
        "User:\nCount",
        "Agent:\nTwelve. JAR_TOKEN=[secret hidden] is set.",
    ] {
        assert!(text.contains(part), "{text}");
    }
    assert_eq!(shown["hidden_count"], 1);
    // The note is in it once, without the prompt that asked for it.
    assert_eq!(text.matches("## Done").count(), 1);
    assert_eq!(desk.rows(&id, "segment").len(), 1);

    let (reply, rows) = desk.client.ask_and_hear(
        "chat.handover",
        json!({ "chat_id": id, "agent": "codex", "model": "large", "preview_id": shown["preview_id"] }),
    );
    assert_eq!(reply["result"], json!({}));
    let has = |table: &str| rows.iter().any(|row| row["table"] == table);
    assert!(has("segment") && has("chat"));
    assert!(
        !rows
            .iter()
            .any(|row| row.to_string().contains("Twelve jars"))
    );
    assert_eq!(desk.processes(), Vec::<String>::new());
    let chat = desk.chat(&id);
    assert_eq!(
        [&chat["agent"], &chat["model"], &chat["effort"]],
        [&json!("codex"), &json!("large"), &Value::Null]
    );
    assert_eq!(chat["agents"], json!(["codex", "claude"]));

    desk.helper.restart();
    desk.client = desk.helper.connect();
    prompt(&mut desk, &id, "Label");
    desk.wait_until(|desk| desk.statuses(&id) == ["ended", "ended", "ended"]);
    let messages = desk.messages(&id);
    let after = [
        format!("handover: {text}"),
        "user: Label".to_string(),
        "agent: Labelled.".to_string(),
    ];
    assert_eq!(messages[4..], after);
    assert!(desk.trace_has(&id, "to_agent", "JAR_TOKEN=[secret hidden]"));
    let segments = desk.rows(&id, "segment");
    assert_eq!(segments.len(), 2);
    assert_eq!(segments[1]["handover_pending"], false);
    assert!(segments[0]["ended_at"].is_number());

    // The choices of the other agent are not taken for Claude's.
    let agents = desk.client.result("agents.list", json!({}));
    assert_eq!(agents["agents"][0]["model"], Value::Null);
    assert_eq!(agents["agents"][1]["model"], "large");

    let mut rebuild = common::command(&desk.helper.data());
    assert!(rebuild.args(["rebuild", &id]).status().unwrap().success());
    assert_eq!(desk.messages(&id), messages);
    desk.close();
}

#[test]
fn a_handover_that_is_refused_leaves_the_chat_as_it_was() {
    let mut desk = Desk::open();
    let id = counted(&mut desk);
    let old = preview(&mut desk, &id, "codex");
    prompt(&mut desk, &id, "Label");
    desk.wait_until(|desk| desk.statuses(&id) == ["ended", "ended"]);
    desk.wait_for_state(&id, "idle");
    // Every agent is asked for its models, and then only the chat's own is left.
    desk.wait_until(|desk| {
        let agents = desk.client.result("agents.list", json!({}));
        let agents = agents["agents"].as_array().unwrap();
        let has_models = |agent: &Value| agent["options"]["models"] != json!([]);
        agents.iter().all(has_models) && desk.processes().len() == 1
    });
    let before = (desk.chat(&id), desk.rows(&id, "segment"), desk.processes());

    // The text is another one by now.
    let refused = hand_over(&mut desk, &id, "codex", &old);
    assert_eq!(code(&refused), "preview_changed");
    // The user has agreed to one agent only.
    let shown = preview(&mut desk, &id, "codex");
    let refused = hand_over(&mut desk, &id, "antigravity", &shown);
    assert_eq!(code(&refused), "preview_changed");
    let unknown = json!({ "chat_id": id, "agent": "codex", "model": "huge" });
    let refused = desk.client.ask("chat.previewHandover", unknown);
    assert_eq!(code(&refused), "bad_params");
    let after = (desk.chat(&id), desk.rows(&id, "segment"), desk.processes());
    assert_eq!(after, before);

    prompt(&mut desk, &id, "Wait");
    desk.wait_until(|desk| desk.statuses(&id).last().unwrap() == "running");
    let refused = hand_over(&mut desk, &id, "codex", &shown);
    assert_eq!(code(&refused), "turn_running");
    let to = json!({ "chat_id": id, "agent": "codex" });
    let refused = desk.client.ask("chat.previewHandover", to);
    assert_eq!(code(&refused), "turn_running");
    assert_eq!(desk.chat(&id)["agent"], "claude");
    desk.close();
}
