//! Summaries: one that a chat's agent writes, and one that a new chat starts with.

// The lint allows `unwrap` in tests, but it can't tell that the helper functions here are test code.
#![allow(clippy::unwrap_used)]

#[path = "common/agent.rs"]
mod agent;
#[path = "common/browser.rs"]
mod browser;
mod common;

use std::fs;
use std::process::Command;

use agent::{Desk, ends, says};
use jdesk_core::summary::SUMMARY_PROMPT;
use serde_json::{Value, json};

const SUMMARY: &str = "## Done\nTwelve jars. JAR_TOKEN=abc is set.\n## Decided\n## Left\n";
const HIDDEN_SUMMARY: &str =
    "## Done\nTwelve jars. JAR_TOKEN=[secret hidden] is set.\n## Decided\n## Left";

fn script() -> Value {
    json!({ "prompts": {
        "Count": [says("Twelve."), ends()],
        "Wait": ["wait_for_cancel", ends()],
        SUMMARY_PROMPT: [says("I look back first."), { "update": {
            "sessionUpdate": "tool_call", "toolCallId": "t-1", "title": "Look", "status": "completed",
        }}, says(SUMMARY), ends()],
    }})
}

fn code(reply: &Value) -> &str {
    reply["error"]["data"]["code"].as_str().unwrap_or("none")
}

/// Has the chat's agent write a summary, and gives the summary's row.
fn write_summary(desk: &mut Desk, id: &str) -> Value {
    let before = desk.listed("summary");
    desk.client
        .result("summary.write", json!({ "chat_id": id }));
    desk.wait_until(|desk| desk.listed("summary") != before);
    desk.wait_for_state(id, "idle");
    desk.listed("summary")[0].clone()
}

#[test]
fn a_summary_is_the_agents_last_reply_in_a_turn_of_its_own() {
    let mut desk = Desk::open();
    let folder = desk.folder("jars", &script());
    let mut make_repo = Command::new("git");
    make_repo.args(["init", "--quiet"]).arg(&folder);
    assert!(make_repo.status().unwrap().success());
    let params = json!({ "folder": folder, "agent": "codex", "text": "Count" });
    let started = desk.client.result("chat.start", params);
    let id = started["chat_id"].as_str().unwrap();
    desk.wait_for_state(id, "idle");

    let summary = write_summary(&mut desk, id);
    assert_eq!(summary["raw"], HIDDEN_SUMMARY);
    assert_eq!(
        (&summary["chat_id"], &summary["agent"]),
        (&json!(id), &json!("codex"))
    );
    let chat = desk.chat(id);
    assert!(summary["project_id"].is_string());
    assert_eq!(summary["project_id"], chat["project_id"]);
    // A summary is not what the chat did last.
    assert_eq!(chat["activity"], "Look");
    let turns = desk.rows(id, "turn");
    assert_eq!(
        (&turns[1]["kind"], &turns[1]["status"]),
        (&json!("summary"), &json!("ended"))
    );

    // The list has the newest one only.
    let newer = write_summary(&mut desk, id);
    assert_ne!(newer["id"], summary["id"]);
    assert_eq!(desk.listed("summary").len(), 1);
    desk.close();
}

#[test]
fn a_chat_that_has_work_writes_no_summary() {
    let mut desk = Desk::open();
    let id = desk.start_chat(&script(), "Wait");
    desk.wait_until(|desk| desk.statuses(&id) == ["running"]);
    let summary = json!({ "chat_id": id });
    let refused = desk.client.ask("summary.write", summary.clone());
    assert_eq!(code(&refused), "turn_running");

    let turn_id = desk.rows(&id, "turn")[0]["id"].clone();
    desk.client
        .result("chat.cancel", json!({ "chat_id": id, "turn_id": turn_id }));
    desk.wait_for_state(&id, "idle");
    let archive = json!({ "chat_id": id, "archived": true });
    desk.client.result("chat.archive", archive);
    let refused = desk.client.ask("summary.write", summary);
    assert_eq!(code(&refused), "read_only");
    assert_eq!(desk.statuses(&id), ["cancelled"]);
    desk.close();
}

#[test]
fn a_new_chat_sends_the_summary_in_front_of_its_first_prompt() {
    let mut desk = Desk::open();
    let id = desk.start_chat(&script(), "Count");
    desk.wait_for_state(&id, "idle");
    let summary = write_summary(&mut desk, &id);

    // The agent does not start, and the helper stops before the prompt goes out.
    let folder = desk.folder("later", &json!({ "exit_at_start": 3 }));
    let start = json!({
        "folder": folder, "agent": "antigravity", "text": "Count", "summary_id": summary["id"],
        "prompt_id": "0f3c2a51-7b6e-4d5a-9a43-2f1b0c9d8e7f",
    });
    let started = desk.client.result("chat.start", start.clone());
    let later = started["chat_id"].as_str().unwrap().to_string();
    desk.wait_for_chat(&later, |chat| !chat["last_error"].is_null());
    desk.helper.restart();
    desk.client = desk.helper.connect();
    fs::write(folder.join("fake-agent.json"), script().to_string()).unwrap();
    desk.client
        .result("chat.releaseQueue", json!({ "chat_id": later }));
    desk.wait_until(|desk| desk.statuses(&later) == ["ended"]);

    let messages = desk.messages(&later);
    assert!(messages[0].starts_with("handover: ") && messages[0].contains(HIDDEN_SUMMARY));
    assert_eq!(messages[1..], ["user: Count", "agent: Twelve."]);
    assert!(desk.trace_has(&later, "to_agent", "JAR_TOKEN=[secret hidden]"));
    assert_eq!(desk.rows(&later, "segment")[0]["handover_pending"], false);
    // It is sent once.
    desk.client
        .result("chat.prompt", json!({ "chat_id": later, "text": "Count" }));
    desk.wait_until(|desk| desk.statuses(&later) == ["ended", "ended"]);
    let handovers = desk.messages(&later);
    let handovers = handovers.iter().filter(|line| line.starts_with("handover"));
    assert_eq!(handovers.count(), 1);

    assert_eq!(
        desk.client.result("chat.start", start.clone())["chat_id"],
        later
    );
    let mut unknown = start;
    unknown["summary_id"] = json!("none");
    unknown["prompt_id"] = Value::Null;
    let refused = desk.client.ask("chat.start", unknown);
    assert_eq!(code(&refused), "bad_params");
    desk.close();
}

#[test]
fn with_summaries_off_none_is_written_or_sent_and_the_old_ones_stay() {
    let mut desk = Desk::open();
    let id = desk.start_chat(&script(), "Count");
    desk.wait_for_state(&id, "idle");
    let summary = write_summary(&mut desk, &id);
    let turn_count = desk.statuses(&id).len();
    let to = json!({ "chat_id": id, "agent": "codex" });
    let text = |desk: &mut Desk| {
        let preview = desk.client.result("chat.previewHandover", to.clone());
        preview["text"].as_str().unwrap().to_string()
    };
    assert!(text(&mut desk).contains("## Done"));

    let set_on = |desk: &mut Desk, is_on: bool| {
        let settings = json!({ "summaries": { "is_on": is_on } });
        desk.client
            .result("settings.set", json!({ "settings": settings }));
    };
    set_on(&mut desk, false);
    assert!(!text(&mut desk).contains("## Done"));
    let refused = desk.client.ask("summary.write", json!({ "chat_id": id }));
    assert_eq!(code(&refused), "summaries_off");
    assert_eq!(desk.statuses(&id).len(), turn_count);
    set_on(&mut desk, true);
    assert_eq!(desk.listed("summary"), [summary]);
    assert!(text(&mut desk).contains("## Done"));
    desk.close();
}
