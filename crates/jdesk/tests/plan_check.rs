//! The figures of a plan whose agent tells them only when it is asked.

// The lint allows `unwrap` in tests, but it can't tell that the helper functions here are test code.
#![allow(clippy::unwrap_used)]

#[path = "common/agent.rs"]
mod agent;
#[path = "common/browser.rs"]
mod browser;
mod common;

use std::fs;
use std::path::Path;
use std::thread;
use std::time::Duration;

use agent::{Desk, ends, says};
use serde_json::{Value, json};

/// What the agent does in a folder with no script of its own.
fn home_script(left: u32) -> Value {
    let limit = format!(
        "### Quota\n- **Made-up Models**\n  - Weekly Limit Remaining: {left}% (resets 2030-01-07 00:42 GMT)"
    );
    json!({ "prompts": { "/usage": [says(&limit), ends()] } })
}

fn chat_script() -> Value {
    json!({ "prompts": { "Hello": [says("Hello."), ends()] } })
}

/// Every prompt that any agent was sent, in order.
fn prompts(home: &Path) -> Vec<String> {
    let text = fs::read_to_string(home.join("prompts.txt")).unwrap_or_default();
    text.lines().map(str::to_string).collect()
}

fn figures(desk: &mut Desk) -> Vec<Value> {
    let usage = desk.client.result("usage.get", json!({}));
    usage["quota"].as_array().unwrap().clone()
}

/// Makes the figures of every plan this old.
fn age_figures(desk: &Desk, minutes: i64) {
    let sql = "UPDATE quota SET seen_at = seen_at - ?1";
    desk.database().execute(sql, [minutes * 60_000]).unwrap();
}

/// Long enough for an agent to have been asked.
fn let_time_pass() {
    thread::sleep(Duration::from_millis(700));
}

#[test]
fn antigravity_is_asked_once_when_a_client_wants_figures_and_no_other_agent_is() {
    let home = tempfile::tempdir().unwrap();
    let mut desk = Desk::open_with_script(home.path(), &home_script(90), "3");
    assert_eq!(figures(&mut desk), Vec::<Value>::new());
    assert_eq!(figures(&mut desk), Vec::<Value>::new());
    desk.client.next_with_method("quota_changed");

    let quota = figures(&mut desk);
    assert_eq!(quota.len(), 1);
    assert_eq!(quota[0]["agent"], "antigravity");
    assert_eq!(quota[0]["used_percent"], 10.0);
    let_time_pass();
    assert_eq!(prompts(home.path()), ["/usage"]);
    let list = desk.client.result("chats.list", json!({}));
    assert_eq!(list["rows"], json!([]));
    // The list has the agents asked for their sessions too.
    desk.wait_until(|desk| desk.processes().is_empty());
    desk.close();
}

#[test]
fn a_turn_of_antigravity_brings_new_figures_once_they_are_old_and_one_of_another_agent_never_does()
{
    let home = tempfile::tempdir().unwrap();
    let mut desk = Desk::open_with_script(home.path(), &home_script(90), "4");
    for agent in ["codex", "claude"] {
        let id = desk.start_chat_with(agent, &chat_script(), "Hello");
        desk.wait_until(|desk| desk.statuses(&id) == ["ended"]);
    }
    let_time_pass();
    assert_eq!(prompts(home.path()), ["Hello", "Hello"]);

    let id = desk.start_chat_with("antigravity", &chat_script(), "Hello");
    desk.client.next_with_method("quota_changed");
    assert_eq!(prompts(home.path())[2..], ["Hello", "/usage"]);
    // The figures are new, so the next turn asks for none.
    let again = json!({ "chat_id": id, "text": "Hello" });
    desk.client.result("chat.prompt", again);
    desk.wait_until(|desk| desk.statuses(&id) == ["ended", "ended"]);
    let_time_pass();
    assert_eq!(prompts(home.path())[4..], ["Hello"]);
    desk.close();
}

#[test]
fn figures_are_asked_for_again_after_a_restart_only_when_they_are_old() {
    let home = tempfile::tempdir().unwrap();
    let mut desk = Desk::open_with_script(home.path(), &home_script(90), "3");
    figures(&mut desk);
    desk.client.next_with_method("quota_changed");
    let restart = |desk: &mut Desk, minutes: i64| {
        age_figures(desk, minutes);
        desk.helper.restart();
        desk.client = desk.helper.connect();
        assert_eq!(figures(desk).len(), 1);
        let_time_pass();
        prompts(home.path()).len()
    };
    assert_eq!(restart(&mut desk, 10), 1);
    assert_eq!(restart(&mut desk, 10), 2);
    desk.close();
}

#[test]
fn a_failure_keeps_the_old_figures_and_is_logged_once() {
    let home = tempfile::tempdir().unwrap();
    let mut desk = Desk::open_with_script(home.path(), &home_script(90), "3");
    figures(&mut desk);
    desk.client.next_with_method("quota_changed");
    let useless = json!({ "prompts": { "/usage": [says("Not now."), ends()] } });
    fs::write(home.path().join("fake-agent.json"), useless.to_string()).unwrap();
    age_figures(&desk, 60);
    desk.helper.restart();
    desk.client = desk.helper.connect();
    for _ in 0..3 {
        assert_eq!(figures(&mut desk)[0]["used_percent"], 10.0);
        let_time_pass();
    }
    assert_eq!(desk.times_logged("how much of its plan"), 1);
    assert_eq!(prompts(home.path()).len(), 2);
    desk.close();
}

#[test]
fn nothing_is_asked_while_no_place_is_free() {
    let home = tempfile::tempdir().unwrap();
    let mut desk = Desk::open_with_script(home.path(), &home_script(90), "1");
    let script = json!({ "prompts": { "Wait": [says("Yes."), "wait_for_cancel", ends()] } });
    let id = desk.start_chat_with("antigravity", &script, "Wait");
    desk.wait_until(|desk| desk.messages(&id).len() == 2);
    assert_eq!(figures(&mut desk), Vec::<Value>::new());
    let_time_pass();
    assert_eq!(prompts(home.path()), ["Wait"]);
    assert_eq!(desk.scopes().len(), 1);
    desk.close();
}
