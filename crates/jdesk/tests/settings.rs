//! What the user has chosen for every window, and what each agent's sign-in is known to be.

// The lint allows `unwrap` in tests, but it can't tell that the helper functions here are test code.
#![allow(clippy::unwrap_used)]

#[path = "common/agent.rs"]
mod agent;
#[path = "common/browser.rs"]
mod browser;
mod common;

use agent::{Desk, ends, says};
use serde_json::{Value, json};

fn chosen(idle_minutes: Value, live_limit: Value) -> Value {
    let model = json!({ "agent": "codex", "model": "large" });
    let new_chat = json!({ "model": model, "effort": "high", "mode": "plan" });
    let alerts = json!({ "needs_answer": true, "finished": false, "failed": true });
    json!({
        "new_chat": new_chat, "idle_minutes": idle_minutes, "live_limit": live_limit,
        "summaries": { "is_on": true, "model": { "agent": "claude", "model": "haiku" }, "is_automatic": false },
        "backup": { "is_on": true }, "read_older_chats": false, "subagents_in_other_agents": false,
        "keep_awake": false, "alerts": alerts,
    })
}

fn set(desk: &mut Desk, settings: &Value) {
    let set = json!({ "settings": settings });
    desk.client.result("settings.set", set);
}

fn sign_ins(desk: &mut Desk) -> Vec<Value> {
    let list = desk.client.result("agents.list", json!({}));
    let agents = list["agents"].as_array().unwrap().iter();
    agents.map(|agent| agent["is_signed_in"].clone()).collect()
}

#[test]
fn a_new_limit_counts_at_once_and_is_kept() {
    let mut desk = Desk::open();
    let usual = desk.client.result("settings.get", json!({}));
    assert_eq!(
        usual["live_limit"],
        json!({ "value": 3.0, "variable": null })
    );
    assert_eq!(usual["settings"]["new_chat"]["mode"], "ask");

    let settings = chosen(Value::Null, json!(1));
    set(&mut desk, &settings);
    let script = json!({ "prompts": { "Wait": [says("Yes."), "wait_for_cancel", ends()] } });
    let first = desk.start_chat(&script, "Wait");
    desk.wait_until(|desk| desk.messages(&first).len() == 2);
    let folder = desk.folder("second", &script);
    let second = json!({ "folder": folder, "agent": "claude", "text": "Wait" });
    let refused = desk.client.ask("chat.start", second.clone());
    assert_eq!(refused["error"]["data"]["code"], "live_limit");
    set(&mut desk, &chosen(Value::Null, json!(2)));
    desk.client.result("chat.start", second);

    let kept = chosen(json!(45), json!(2));
    set(&mut desk, &kept);
    desk.helper.restart();
    desk.client = desk.helper.connect();
    let read = desk.client.result("settings.get", json!({}));
    assert_eq!(read["settings"], kept);
    assert_eq!(read["idle_minutes"]["value"], 45.0);
    desk.close();
}

#[test]
fn a_variable_wins_and_a_limit_out_of_range_is_refused() {
    let mut desk = Desk::open_with(vec![("JDESK_IDLE_MINUTES", "0.5".to_string())]);
    set(&mut desk, &chosen(json!(45), Value::Null));
    let read = desk.client.result("settings.get", json!({}));
    let fixed = json!({ "value": 0.5, "variable": "JDESK_IDLE_MINUTES" });
    assert_eq!(read["idle_minutes"], fixed);
    assert_eq!(read["settings"]["idle_minutes"], 45);
    for (idle, live) in [
        (json!(0), json!(1)),
        (json!(5), json!(0)),
        (json!(5), json!(21)),
    ] {
        let params = json!({ "settings": chosen(idle, live) });
        let refused = desk.client.ask("settings.set", params);
        assert_eq!(refused["error"]["data"]["code"], "bad_params");
    }
    desk.close();
}

#[test]
fn a_sign_in_that_runs_out_is_known_until_a_check_finds_it_works() {
    let home = tempfile::tempdir().unwrap();
    let lost = json!({ "fail": { "code": -32000, "message": "Authentication required" } });
    let script = json!({ "prompts": { "Hello": [says("Hello."), ends()], "Lose it": [lost] } });
    let mut desk = Desk::open_with_script(home.path(), &script, "3");
    let id = desk.start_chat(&script, "Hello");
    desk.wait_until(|desk| desk.statuses(&id) == ["ended"]);
    // The other two are asked with no chat.
    desk.wait_until(|desk| sign_ins(desk) == [json!(true), json!(true), json!(true)]);

    let prompt = json!({ "chat_id": id, "text": "Lose it" });
    desk.client.result("chat.prompt", prompt);
    desk.wait_until(|desk| sign_ins(desk)[0] == json!(false));
    desk.client
        .result("agents.check", json!({ "agent": "claude" }));
    assert_eq!(sign_ins(&mut desk)[0], json!(true));

    let signed_out = json!({ "sign_in": "unauthenticated" });
    std::fs::write(home.path().join("fake-agent.json"), signed_out.to_string()).unwrap();
    desk.client
        .result("agents.check", json!({ "agent": "codex" }));
    let agents = desk.client.result("agents.list", json!({}));
    let codex = &agents["agents"][1];
    assert_eq!(codex["is_signed_in"], false);
    assert_eq!(codex["sign_in_command"], "codex login");
    desk.close();
}
