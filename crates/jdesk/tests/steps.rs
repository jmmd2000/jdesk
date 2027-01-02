#![allow(clippy::unwrap_used)]

#[path = "common/agent.rs"]
mod agent;
#[path = "common/browser.rs"]
mod browser;
mod common;

use agent::Desk;
use serde_json::{Value, json};

#[test]
fn a_call_has_a_small_plain_tail_and_fetches_the_whole_text_on_request() {
    let mut desk = Desk::open();
    let command = "printf '%s\n' apples\nprintf '%s\n' pears";
    let printed = format!(
        "First line\n{}\n\x1b[31m<em>last line</em>\x1b[0m\npassword={}",
        "é".repeat(34_000),
        "orchard"
    );
    let script = json!({ "prompts": { "Check the fruit.": [
        { "update": {
            "sessionUpdate": "tool_call", "toolCallId": "count", "kind": "execute",
            "status": "in_progress", "title": "Count fruit", "rawInput": { "command": command }
        }},
        { "update": {
            "sessionUpdate": "tool_call_update", "toolCallId": "count",
            "status": "failed", "rawOutput": printed
        }},
        { "end": { "stopReason": "end_turn" } }
    ] } });
    let chat = desk.start_chat(&script, "Check the fruit.");
    desk.wait_until(|desk| desk.statuses(&chat) == ["ended"]);
    let history = desk
        .client
        .result("chat.history", json!({ "chat_id": chat }));
    let row = history["rows"]
        .as_array()
        .unwrap()
        .iter()
        .find(|entry| entry["table"] == "tool_call")
        .unwrap();
    let row = &row["row"];
    assert_eq!(row["has_text"], true);
    assert!(row.get("input_preview").is_none());
    assert!(row.get("output_preview").is_none());

    let path = format!("/tool-calls/{}", row["id"].as_str().unwrap());
    assert_eq!(desk.helper.get(&path, &[]).status, 401);
    let sign_in = desk.helper.sign_in();
    let headers = [("Cookie", sign_in.cookie.as_str())];
    let response = desk.helper.get(&path, &headers);
    assert_eq!(response.status, 200);
    let preview: Value = serde_json::from_str(&response.body).unwrap();
    assert_eq!(preview["input"], command);
    assert_eq!(preview["has_more"], true);
    let output = preview["output"].as_str().unwrap();
    assert!(output.len() <= 32 * 1024);
    assert!(!output.contains("First line"));
    assert!(!output.contains('\u{1b}'));
    assert!(output.ends_with("<em>last line</em>\npassword=[secret hidden]"));

    let response = desk.helper.get(&format!("{path}?all=true"), &headers);
    let complete: Value = serde_json::from_str(&response.body).unwrap();
    assert_eq!(complete["has_more"], false);
    assert!(
        complete["output"]
            .as_str()
            .unwrap()
            .starts_with("First line\n")
    );
    desk.close();
}

#[test]
fn the_whole_output_of_a_running_codex_command_can_be_read() {
    let mut desk = Desk::open();
    let partial = |text| {
        json!({"update": {
            "sessionUpdate": "tool_call_update",
            "toolCallId": "count",
            "status": "in_progress",
            "_meta": {"terminal_output_delta": {"data": text, "terminal_id": "count"}}
        }})
    };
    let script = json!({ "prompts": { "Watch the fruit count.": [
        { "update": {
            "sessionUpdate": "tool_call", "toolCallId": "count", "kind": "execute",
            "status": "in_progress", "title": "Count the fruit", "rawInput": { "command": "count fruit" }
        }},
        partial(format!("Counting began.\n{}", "fruit\n".repeat(7_000))),
        partial("Counting is still going.\n".to_string()),
        "wait_for_cancel",
        { "end": { "stopReason": "cancelled" } }
    ] } });
    let chat = desk.start_chat_with("codex", &script, "Watch the fruit count.");
    desk.wait_until(|desk| !desk.rows(&chat, "tool_call").is_empty());
    let sign_in = desk.helper.sign_in();
    let headers = [("Cookie", sign_in.cookie.as_str())];
    let row = desk.rows(&chat, "tool_call").remove(0);
    let path = format!("/tool-calls/{}", row["id"].as_str().unwrap());
    let first = desk.helper.get(&path, &headers);
    assert_eq!(first.status, 200);
    assert_eq!(first.header("content-type").unwrap(), "application/json");
    desk.wait_until(|desk| {
        desk.helper
            .get(&path, &headers)
            .body
            .contains("Counting is still going.")
    });
    let preview: Value = serde_json::from_str(&desk.helper.get(&path, &headers).body).unwrap();
    assert_eq!(preview["has_more"], true);
    assert!(
        !preview["output"]
            .as_str()
            .unwrap()
            .contains("Counting began.")
    );
    let full = format!("{path}?all=true");
    let complete: Value = serde_json::from_str(&desk.helper.get(&full, &headers).body).unwrap();
    assert!(
        complete["output"]
            .as_str()
            .unwrap()
            .starts_with("Counting began.\n")
    );

    desk.helper.restart();
    let response = desk.helper.get(&full, &headers);
    let after: Value = serde_json::from_str(&response.body).unwrap();
    assert_eq!(after["output"], complete["output"]);
    desk.close();
}

#[test]
fn step_text_hides_secrets_in_preview_and_full_output() {
    let mut desk = Desk::open();
    let command_secret = "harbour1234567890abcdef";
    let early_secret = "Lantern1234567890abcdef12345678";
    let tail_secret = "Beacon1234567890abcdef12345678";
    let command = format!("API_KEY={command_secret} printf 'check'");
    let printed = format!(
        "Early ghp_{early_secret}\n{}\nTail sk-{tail_secret}",
        "wave\n".repeat(8_000),
    );
    let script = json!({ "prompts": { "Check secrets.": [
        { "update": {
            "sessionUpdate": "tool_call", "toolCallId": "secret-step", "kind": "execute",
            "status": "in_progress", "title": "Check secrets", "rawInput": { "command": command }
        }},
        { "update": {
            "sessionUpdate": "tool_call_update", "toolCallId": "secret-step",
            "status": "completed", "rawOutput": printed
        }},
        { "end": { "stopReason": "end_turn" } }
    ] } });
    let chat = desk.start_chat(&script, "Check secrets.");
    desk.wait_until(|desk| desk.statuses(&chat) == ["ended"]);
    let row = desk.rows(&chat, "tool_call").remove(0);
    let path = format!("/tool-calls/{}", row["id"].as_str().unwrap());
    let sign_in = desk.helper.sign_in();
    let headers = [("Cookie", sign_in.cookie.as_str())];

    let preview: Value = serde_json::from_str(&desk.helper.get(&path, &headers).body).unwrap();
    assert_eq!(preview["has_more"], true);
    let preview_input = preview["input"].as_str().unwrap();
    assert!(!preview_input.contains(command_secret));
    assert!(preview_input.contains("API_KEY=[secret hidden]"));
    let preview_output = preview["output"].as_str().unwrap();
    assert!(!preview_output.contains(tail_secret));
    assert!(preview_output.ends_with("Tail [secret hidden]"));

    let full: Value =
        serde_json::from_str(&desk.helper.get(&format!("{path}?all=true"), &headers).body).unwrap();
    assert_eq!(full["has_more"], false);
    let full_input = full["input"].as_str().unwrap();
    assert!(!full_input.contains(command_secret));
    assert!(full_input.contains("API_KEY=[secret hidden]"));
    let full_output = full["output"].as_str().unwrap();
    assert!(!full_output.contains(early_secret));
    assert!(!full_output.contains(tail_secret));
    assert!(full_output.starts_with("Early [secret hidden]\n"));
    assert!(full_output.ends_with("Tail [secret hidden]"));
    desk.close();
}
