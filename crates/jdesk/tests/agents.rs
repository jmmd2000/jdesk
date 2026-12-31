//! What the helper does differently for each agent.

// The lint allows `unwrap` in tests, but it can't tell that the helper functions here are test code.
#![allow(clippy::unwrap_used)]

#[path = "common/agent.rs"]
mod agent;
#[path = "common/browser.rs"]
mod browser;
mod common;

use std::fs;

use agent::{Desk, ends, says};
use browser::Helper;
use serde_json::{Value, json};

/// A helper that puts a chat to sleep after two seconds.
fn sleepy_desk() -> Desk {
    Desk::open_with(vec![("JDESK_IDLE_MINUTES", "0.033".to_string())])
}

fn two_prompts() -> Value {
    json!({
        "First": [says("One."), ends()],
        "Second": [says("Two."), ends()],
    })
}

#[test]
fn codex_signs_in_before_its_session_opens_and_never_in_a_browser() {
    let mut desk = Desk::open();
    let script = json!({ "sign_in": "unknown", "prompts": two_prompts() });
    let id = desk.start_chat_with("codex", &script, "First");
    let chat = desk.wait_for_state(&id, "idle");
    assert_eq!(chat["mode"], "read-only");
    let sent: Vec<String> = desk
        .trace(&id)
        .into_iter()
        .filter(|line| line.starts_with("to_agent"))
        .collect();
    let place = |text: &str| sent.iter().position(|line| line.contains(text));
    assert!(place("authenticate").unwrap() < place("session/new").unwrap());
    assert!(sent[place("authenticate").unwrap()].contains("chat-gpt-device-code"));

    let script = json!({ "refuses_sign_in": true, "prompts": two_prompts() });
    let id = desk.start_chat_with("codex", &script, "First");
    let chat = desk.wait_for_chat(&id, |chat| chat["queue_held"] == true);
    let reason = "Codex is not signed in. Run `codex login` in a terminal, then try again.";
    assert_eq!(chat["last_error"], reason);
    assert!(!desk.trace_has(&id, "to_agent", "session/new"));
    desk.close();
}

#[test]
fn codex_plans_in_the_mode_that_asks_first() {
    let mut desk = Desk::open();
    let id = desk.start_chat_with("codex", &json!({ "prompts": two_prompts() }), "First");
    desk.wait_for_state(&id, "idle");
    let set_mode = |desk: &mut Desk, mode: &str| {
        let params = json!({ "chat_id": id, "option": "mode", "value": mode });
        let answer = desk.client.ask("chat.setOption", params);
        assert_eq!(answer["result"], json!({}));
        assert_eq!(desk.chat(&id)["mode"], mode);
        let sent = desk.trace(&id);
        let last_two = sent
            .iter()
            .filter(|line| line.contains("session/set_"))
            .rev()
            .take(2);
        last_two.cloned().collect::<Vec<_>>()
    };
    let [option, mode] = &set_mode(&mut desk, "plan")[..] else {
        panic!("two requests were not sent");
    };
    assert!(mode.contains("read-only"));
    assert!(option.contains("collaboration_mode") && option.contains("plan"));

    let [option, mode] = &set_mode(&mut desk, "free")[..] else {
        panic!("two requests were not sent");
    };
    assert!(mode.contains("free"));
    assert!(option.contains("collaboration_mode") && option.contains("default"));
    desk.close();
}

/// Antigravity gives no error of its own for a session that is gone, so any error counts as one.
#[test]
fn an_agent_that_crashes_as_it_wakes_keeps_its_session() {
    let mut desk = sleepy_desk();
    let script = json!({ "crashes_at_resume": true, "prompts": two_prompts() });
    let folder = desk.folder("work", &script);
    let params = json!({ "folder": folder, "agent": "antigravity", "text": "First" });
    let started = desk.client.result("chat.start", params);
    let id = started["chat_id"].as_str().unwrap().to_string();
    desk.wait_until(|desk| desk.statuses(&id) == ["ended"]);
    desk.wait_until(|desk| desk.scopes().is_empty());

    fs::write(folder.join("crash"), "").unwrap();
    let params = json!({ "chat_id": id, "text": "Second" });
    desk.client.result("chat.prompt", params);
    let chat = desk.wait_for_chat(&id, |chat| chat["queue_held"] == true);
    assert_eq!(chat["last_error"], "The agent stopped with exit code 9.");
    assert_eq!(desk.rows(&id, "segment").len(), 1);

    fs::remove_file(folder.join("crash")).unwrap();
    let params = json!({ "chat_id": id });
    desk.client.result("chat.releaseQueue", params);
    desk.wait_until(|desk| desk.statuses(&id) == ["ended", "ended"]);
    assert_eq!(desk.rows(&id, "segment").len(), 1);
    assert_eq!(desk.messages(&id)[3], "agent: Two.");
    desk.close();
}

#[test]
fn the_plan_that_an_agent_tells_of_is_in_the_agents_list() {
    let mut desk = Desk::open();
    let status = json!({
        "state": "authenticated",
        "accounts": [{ "label": "Made-up Plan", "active": true, "email": "someone@example.com" }],
    });
    let script = json!({ "prompts": { "Hello": [
        { "notify": { "method": "auth/status_update", "params": status } },
        ends(),
    ]}});
    let id = desk.start_chat(&script, "Hello");
    desk.wait_until(|desk| desk.statuses(&id) == ["ended"]);
    let agents = desk.client.result("agents.list", json!({}));
    assert_eq!(agents["agents"][0]["plan"], "Made-up Plan");
    assert_eq!(agents["agents"][1]["plan"], Value::Null);
    desk.close();
}

#[test]
fn the_plan_of_antigravity_comes_from_the_reply_to_its_usage_command() {
    let mut desk = Desk::open();
    let script = json!({ "prompts": { "/usage": [
        says("### Quota\n- **Made-up Models**\n"),
        says("  - Weekly Limit Remaining: 90% (resets 2030-01-07 00:42 GMT)"),
        ends(),
    ]}});
    let id = desk.start_chat_with("antigravity", &script, "/usage");
    desk.wait_until(|desk| desk.statuses(&id) == ["ended"]);
    let usage = desk.client.result("usage.get", json!({ "chat_id": id }));
    let meter = &usage["quota"][0];
    assert_eq!(meter["agent"], "antigravity");
    assert_eq!(meter["pool"], "Made-up Models");
    assert_eq!(meter["used_percent"], 10.0);
    assert_eq!(meter["resets_at"], 1_893_976_920_000_i64);
    desk.close();
}

#[test]
fn a_helper_with_no_adapters_starts_and_says_which_agents_are_missing() {
    let mut helper = Helper::start_with(Vec::new());
    let mut client = helper.connect();
    let agents = client.result("agents.list", json!({}));
    for agent in agents["agents"].as_array().unwrap() {
        assert_eq!(agent["is_available"], false);
    }
    let folder = helper.parent.path();
    let params = json!({ "folder": folder, "agent": "claude", "text": "Hello" });
    let refused = client.ask("chat.start", params);
    assert_eq!(refused["error"]["data"]["code"], "agent_unavailable");
    helper.stop();
}
