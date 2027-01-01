//! What the logs hold after chats and pages that try to put text of their own in them.

// The lint allows `unwrap` in tests, but it can't tell that the helper functions here are test code.
#![allow(clippy::unwrap_used)]

#[path = "common/agent.rs"]
mod agent;
#[path = "common/browser.rs"]
mod browser;
mod common;

use agent::Desk;
use common::{command, log_text};
use serde_json::{Value, json};

const MARKER: &str = "garnet-heron";

fn page_log(lines: &[Value]) -> Value {
    json!({
        "source": { "build": "1798756319858", "browser": { "name": "Edge", "version": 143 } },
        "lines": lines,
    })
}

fn closed(code: usize) -> Value {
    json!({ "at": 1_798_675_200_000_i64, "page": "/chat", "event": { "kind": "socket_closed", "code": code }, "count": 1 })
}

fn code(reply: &Value) -> &str {
    reply["error"]["data"]["code"].as_str().unwrap_or("none")
}

#[test]
fn a_page_can_put_its_lines_in_the_log_and_no_text_of_its_own() {
    let mut desk = Desk::open();
    let mut line = closed(1006);
    line["count"] = json!(3);
    desk.client.result("page.log", page_log(&[line]));
    let expected = "warn page /chat: the connection closed with code 1006, 3 times (2026-12-31T00:00:00Z, Edge 143, build 1798756319858)";
    assert!(log_text(&desk.helper.data()).contains(expected));

    let error = |field: &str, value: Value| {
        let mut line = closed(1);
        line["event"] = json!({
            "kind": "error", "from": "an error that nothing caught", "name": "TypeError", "words": null, "places": [],
        });
        line["event"][field] = value;
        line
    };
    let place = json!([{ "file": format!("/chat/{MARKER}"), "line": 1, "column": 1 }]);
    let too_many: Vec<Value> = (0..21).map(closed).collect();
    let mut on_marker = closed(1);
    on_marker["page"] = json!(format!("/chat/{MARKER}"));
    for lines in [
        vec![error("name", json!(MARKER))],
        vec![error("words", json!(MARKER))],
        vec![error("places", place)],
        vec![on_marker],
        too_many,
        Vec::new(),
    ] {
        let reply = desk.client.ask("page.log", page_log(&lines));
        assert_eq!(code(&reply), "bad_params", "{lines:?}");
    }
    assert!(!log_text(&desk.helper.data()).contains(MARKER));
}

#[test]
fn a_page_gets_sixty_lines_a_minute_in_the_log() {
    let mut desk = Desk::open();
    for request in 0..5 {
        let lines: Vec<Value> = (0..20).map(|line| closed(request * 20 + line)).collect();
        desk.client.result("page.log", page_log(&lines));
    }
    let log = log_text(&desk.helper.data());
    assert_eq!(log.matches("warn page /chat").count(), 60);
}

/// Starts chats whose folder, title and messages have the marker, with an agent that repeats its folder in its refusals.
fn fill_with_markers(desk: &mut Desk) {
    let working = json!({ "prompts": { MARKER: [{ "end": { "stopReason": "end_turn" } }] } });
    let refusing = json!({ "refuses_sessions": true });
    for (name, script) in [("works", &working), ("refuses", &refusing)] {
        let folder = desk.folder(&format!("{MARKER} {name}"), script);
        let params = json!({ "folder": folder, "agent": "claude", "text": MARKER });
        let started = desk.client.result("chat.start", params);
        let id = started["chat_id"].as_str().unwrap().to_string();
        let title = json!({ "chat_id": id, "title": MARKER });
        desk.client.result("chat.rename", title);
        desk.wait_for_chat(&id, |chat| chat["state"] != "working");
    }
    let gone = desk.helper.parent.path().join(MARKER).join("gone");
    let params = json!({ "folder": gone, "agent": "claude", "text": MARKER });
    assert_eq!(
        code(&desk.client.ask("chat.start", params)),
        "folder_missing"
    );
    let search = json!({ "text": format!("\"{MARKER}\" AND (") });
    desk.client.ask("search.find", search);
    desk.client.ask(MARKER, json!({ MARKER: MARKER }));
}

#[test]
fn no_log_and_no_report_has_a_title_a_folder_or_a_message_of_a_chat() {
    let mut desk = Desk::open();
    fill_with_markers(&mut desk);
    let log = log_text(&desk.helper.data());
    assert!(!log.contains(MARKER), "{log}");

    let source = page_log(&[])["source"].clone();
    let reply = desk
        .client
        .result("report.get", json!({ "source": source }));
    let from_page = reply["text"].as_str().unwrap().to_string();
    assert!(from_page.contains("Browser        Edge 143"), "{from_page}");
    let from_terminal = report(&desk);
    desk.helper.kill();
    let without_helper = report(&desk);
    assert!(without_helper.contains("The helper doesn't run"));
    for text in [from_page, from_terminal, without_helper] {
        assert!(text.contains("info the log of jdesk"), "{text}");
        assert!(text.contains("\"keep_awake\": true"), "{text}");
        assert!(!text.contains(MARKER), "{text}");
    }
}

/// What `jdesk report` prints.
fn report(desk: &Desk) -> String {
    let output = command(&desk.helper.data()).arg("report").output().unwrap();
    assert!(output.status.success());
    String::from_utf8(output.stdout).unwrap()
}

#[test]
fn the_log_says_that_an_agent_refused_and_leaves_out_its_words() {
    let home = tempfile::tempdir().unwrap();
    let refusing = json!({ "refuses_sessions": true });
    let mut desk = Desk::open_with_script(home.path(), &refusing, "3");
    desk.client.result("agents.list", json!({}));
    desk.wait_until(|desk| log_text(&desk.helper.data()).contains("did not tell what it offers"));
    let log = log_text(&desk.helper.data());
    assert!(log.contains("the agent refused to open a session"), "{log}");
    // The fake agent starts its reason with it.
    assert!(!log.contains("Not these"), "{log}");
}
