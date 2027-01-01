//! The figures of a plan, as an agent tells them when it is asked.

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
    lines(home, "prompts.txt")
}

fn lines(home: &Path, file: &str) -> Vec<String> {
    let text = fs::read_to_string(home.join(file)).unwrap_or_default();
    text.lines().map(str::to_string).collect()
}

/// The reply of Claude and Codex to `quota/status`.
fn quota(percent: u32) -> Value {
    let meter = json!({ "meterId": "week", "label": "Week", "usedPercent": percent });
    json!({ "pools": [{ "poolId": "plan", "label": "Plan", "meters": [meter] }] })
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
fn every_agent_is_asked_once_when_a_client_wants_figures() {
    let home = tempfile::tempdir().unwrap();
    let mut script = home_script(90);
    script["quota"] = quota(20);
    let mut desk = Desk::open_with_script(home.path(), &script, "3");
    // The second request comes while the agents are asked, or after one has answered.
    figures(&mut desk);
    figures(&mut desk);
    for _ in 0..3 {
        desk.client.next_with_method("quota_changed");
    }

    let mut used: Vec<_> = figures(&mut desk)
        .iter()
        .map(|meter| {
            (
                meter["agent"].to_string(),
                meter["used_percent"].to_string(),
            )
        })
        .collect();
    used.sort();
    let expected = [
        ("antigravity", "10.0"),
        ("claude", "20.0"),
        ("codex", "20.0"),
    ];
    assert_eq!(
        used,
        expected.map(|(agent, percent)| (format!("\"{agent}\""), percent.to_string()))
    );
    let_time_pass();
    // No agent but Antigravity is sent a prompt, which would cost tokens.
    assert_eq!(prompts(home.path()), ["/usage"]);
    assert_eq!(lines(home.path(), "sessions.txt").len(), 3);
    let list = desk.client.result("chats.list", json!({}));
    assert_eq!(list["rows"], json!([]));
    // The list has the agents asked for their sessions too.
    desk.wait_until(|desk| desk.processes().is_empty());
    desk.close();
}

#[test]
fn antigravity_is_asked_again_in_the_session_that_it_was_asked_in_before() {
    let home = tempfile::tempdir().unwrap();
    let mut desk = Desk::open_with_script(home.path(), &home_script(90), "4");
    figures(&mut desk);
    desk.client.next_with_method("quota_changed");
    let_time_pass();
    let resumed = || {
        let mut opened = lines(home.path(), "sessions.txt");
        opened.retain(|line| line.starts_with("session/resume session-"));
        opened
    };
    assert_eq!(resumed(), Vec::<String>::new());
    for _ in 0..2 {
        age_figures(&desk, 1);
        figures(&mut desk);
        desk.client.next_with_method("quota_changed");
        let_time_pass();
    }
    let [second, third] = &resumed()[..] else {
        panic!("it was not asked in an earlier session twice");
    };
    assert_eq!(second, third);
    assert_eq!(prompts(home.path()), ["/usage"; 3]);
    desk.close();
}

#[test]
fn a_turn_of_antigravity_brings_new_figures_and_another_agent_is_never_sent_the_command() {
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
    assert_eq!(restart(&mut desk, 0), 1);
    assert_eq!(restart(&mut desk, 1), 2);
    desk.close();
}

#[test]
fn a_failure_keeps_the_old_figures_and_is_logged_once() {
    let home = tempfile::tempdir().unwrap();
    let mut desk = Desk::open_with_script(home.path(), &home_script(90), "3");
    figures(&mut desk);
    desk.client.next_with_method("quota_changed");
    let useless =
        json!({ "prompts": { "/usage": [says("Not now."), ends()] }, "quota": quota(20) });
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
