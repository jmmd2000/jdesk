//! What an agent offers before its first chat.

// The lint allows `unwrap` in tests, but it can't tell that the helper functions here are test code.
#![allow(clippy::unwrap_used)]

#[path = "common/agent.rs"]
mod agent;
#[path = "common/browser.rs"]
mod browser;
mod common;

use std::fs;

use agent::{Desk, ends, says, with_program};
use serde_json::{Value, json};

const ASKED: &str = "what it offers";

fn choices(desk: &mut Desk) -> Vec<Value> {
    let list = desk.client.result("agents.list", json!({}));
    list["agents"].as_array().unwrap().clone()
}

/// How many models each agent has to pick from.
fn model_counts(desk: &mut Desk) -> Vec<usize> {
    let count = |agent: &Value| agent["options"]["models"].as_array().unwrap().len();
    choices(desk).iter().map(count).collect()
}

fn command_script() -> Value {
    json!({ "commands": [{ "name": "review", "description": "Review", "input": null }] })
}

#[test]
fn an_agent_with_no_chat_tells_what_it_offers_once_and_leaves_nothing_behind() {
    let home = tempfile::tempdir().unwrap();
    let mut desk = Desk::open_with_script(home.path(), &command_script(), "3");
    // The first list doesn't wait for the agents.
    assert_eq!(model_counts(&mut desk), [0, 0, 0]);
    desk.client.next_with_method("agents_changed");
    desk.wait_until(|desk| model_counts(desk) == [3, 3, 3]);
    let agents = choices(&mut desk);
    for agent in &agents {
        let models = agent["options"]["models"].as_array().unwrap();
        assert_eq!(models.len(), 3, "{agent}");
        assert_eq!(agent["model"], "small");
        assert_eq!(agent["effort"], "low");
        assert_eq!(agent["commands"][0]["name"], "review");
    }
    // The modes of Antigravity are a fixed list, and not what its session says.
    let modes = |agent: &Value| agent["options"]["modes"].as_array().unwrap().len();
    assert_eq!((modes(&agents[0]), modes(&agents[2])), (3, 4));

    let list = desk.client.result("chats.list", json!({}));
    assert_eq!(list["rows"], json!([]));
    // The list has the agents asked for their sessions too.
    desk.wait_until(|desk| desk.processes().is_empty());
    assert_eq!(desk.times_logged(ASKED), 3);

    // The log starts again with each run.
    desk.helper.restart();
    desk.client = desk.helper.connect();
    assert_eq!(model_counts(&mut desk), [3, 3, 3]);
    std::thread::sleep(std::time::Duration::from_millis(500));
    assert_eq!(desk.times_logged(ASKED), 0);
    desk.close();
}

#[test]
fn agents_that_have_one_place_between_them_are_all_asked() {
    let home = tempfile::tempdir().unwrap();
    let mut desk = Desk::open_with_script(home.path(), &command_script(), "1");
    model_counts(&mut desk);
    desk.wait_until(|desk| desk.times_logged(ASKED) == 3);
    assert_eq!(model_counts(&mut desk), [3, 3, 3]);
    desk.close();
}

#[test]
fn an_agent_that_does_not_tell_is_asked_once_and_logged_once() {
    let home = tempfile::tempdir().unwrap();
    let mut desk = Desk::open_with_script(home.path(), &json!({ "exit_at_start": 4 }), "3");
    model_counts(&mut desk);
    desk.wait_until(|desk| desk.times_logged("did not tell") == 3);
    assert_eq!(model_counts(&mut desk), [0, 0, 0]);
    std::thread::sleep(std::time::Duration::from_millis(500));
    assert_eq!(desk.times_logged("did not tell"), 3);
    assert_eq!(desk.processes(), Vec::<String>::new());
    desk.close();
}

#[test]
fn an_agent_is_asked_only_when_a_place_is_free() {
    let home = tempfile::tempdir().unwrap();
    let mut desk = Desk::open_with_script(home.path(), &json!({}), "1");
    let script = json!({ "prompts": { "Wait": [says("Yes."), "wait_for_cancel", ends()] } });
    let id = desk.start_chat(&script, "Wait");
    desk.wait_until(|desk| desk.messages(&id).len() == 2);
    // The chat's own agent has had a session now.
    assert_eq!(model_counts(&mut desk), [3, 0, 0]);
    std::thread::sleep(std::time::Duration::from_millis(500));
    assert_eq!(desk.times_logged(ASKED), 0);
    assert_eq!(desk.scopes().len(), 1);
    desk.close();
}

fn choice_of(desk: &mut Desk, kind: &str) -> Value {
    choices(desk)
        .into_iter()
        .find(|choice| choice["agent"] == kind)
        .unwrap()
}

fn codex_choice(desk: &mut Desk) -> Value {
    choice_of(desk, "codex")
}

fn script_for_plan(plan: &str, extra_model: Option<&str>) -> Value {
    json!({
        "sign_in": "authenticated",
        "plan": plan,
        "extra_model": extra_model,
        "commands": [],
        "other_prompts": [ends()],
    })
}

#[test]
fn an_old_check_refreshes_the_plan_and_offer_even_after_a_chat() {
    let home = tempfile::Builder::new().suffix("_test").tempdir().unwrap();
    let mut desk = Desk::open_with_script(home.path(), &script_for_plan("Meadow", None), "3");
    let id = desk.start_chat_with("codex", &script_for_plan("Meadow", None), "First");
    desk.wait_until(|desk| desk.statuses(&id) == ["ended"]);
    choices(&mut desk);
    desk.wait_until(|desk| model_counts(desk) == [3, 3, 3]);
    desk.wait_until(|desk| desk.times_logged(ASKED) >= 2);
    std::fs::write(
        home.path().join("fake-agent.json"),
        script_for_plan("Orchard", Some("wide")).to_string(),
    )
    .unwrap();
    desk.database()
        .execute("UPDATE offer SET seen_at = 0 WHERE agent = 'codex'", [])
        .unwrap();
    desk.helper.restart();
    desk.client = desk.helper.connect();

    let old = codex_choice(&mut desk);
    assert_eq!(old["options"]["models"].as_array().unwrap().len(), 3);
    desk.wait_until(|desk| {
        let choice = codex_choice(desk);
        choice["plan"] == "Orchard" && choice["options"]["models"].as_array().unwrap().len() == 4
    });
    desk.close();
}

#[test]
fn a_chat_session_updates_the_saved_offer_only_when_it_changes() {
    let home = tempfile::Builder::new().suffix("_test").tempdir().unwrap();
    let mut desk = Desk::open_with_script(home.path(), &script_for_plan("Meadow", None), "3");
    choices(&mut desk);
    desk.wait_until(|desk| model_counts(desk) == [3, 3, 3]);
    desk.wait_until(|desk| desk.times_logged(ASKED) == 3);
    let mut script = script_for_plan("Orchard", Some("wide"));
    script["other_prompts"] = json!(["wait_for_cancel", ends()]);
    let first = desk.start_chat_with("codex", &script, "First");
    desk.wait_until(|desk| desk.statuses(&first) == ["running"]);

    let database = desk.database();
    let read = || -> (String, i64) {
        database
            .query_row(
                "SELECT options, seen_at FROM offer WHERE agent = 'codex'",
                [],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .unwrap()
    };
    let changed = read();
    assert!(changed.0.contains("wide"));
    let next = desk.start_chat_with("codex", &script, "Next");
    desk.wait_until(|desk| desk.statuses(&next) == ["running"]);
    assert_eq!(read(), changed);
    desk.close();
}

#[test]
fn an_empty_session_model_list_keeps_the_saved_offer() {
    let home = tempfile::Builder::new().suffix("_test").tempdir().unwrap();
    let mut desk =
        Desk::open_with_script(home.path(), &script_for_plan("Meadow", Some("wide")), "3");
    desk.client
        .result("agents.check", json!({ "agent": "codex" }));
    let saved = codex_choice(&mut desk);
    assert_eq!(saved["options"]["models"].as_array().unwrap().len(), 4);
    let mut script = script_for_plan("Meadow", None);
    script["empty_models"] = json!(true);
    script["other_prompts"] = json!(["wait_for_cancel", ends()]);
    let id = desk.start_chat_with("codex", &script, "First");
    desk.wait_until(|desk| desk.statuses(&id) == ["running"]);

    let segment = desk.rows(&id, "segment").pop().unwrap();
    assert_eq!(segment["options"]["models"], json!([]));
    let listed = codex_choice(&mut desk);
    assert_eq!(listed["options"]["models"], saved["options"]["models"]);
    assert_eq!(listed["model"], saved["model"]);
    let stored: String = desk
        .database()
        .query_row(
            "SELECT options FROM offer WHERE agent = 'codex'",
            [],
            |row| row.get(0),
        )
        .unwrap();
    let stored: Value = serde_json::from_str(&stored).unwrap();
    assert_eq!(stored["models"], saved["options"]["models"]);
    desk.close();
}

#[test]
fn a_new_claude_sign_in_is_seen_from_its_file_time() {
    checks_sign_in_after_change("claude", Some("claude-config/.credentials.json"));
}

#[test]
fn a_new_codex_sign_in_is_seen_from_its_file_time() {
    checks_sign_in_after_change("codex", Some("codex-config/auth.json"));
}

#[test]
fn a_new_antigravity_sign_in_is_seen_from_its_file_time() {
    checks_sign_in_after_change(
        "antigravity",
        Some(".gemini/antigravity-cli/antigravity-oauth-token-unified"),
    );
}

#[test]
fn a_new_antigravity_sign_in_in_the_keyring_is_seen_without_a_file() {
    checks_sign_in_after_change("antigravity", None);
}

fn checks_sign_in_after_change(kind: &str, file: Option<&str>) {
    let home = tempfile::Builder::new().suffix("_test").tempdir().unwrap();
    let path = home.path();
    let script = path.join("fake-agent.json");
    fs::write(&script, json!({ "refuses_sign_in": true }).to_string()).unwrap();
    let changed = path.join(file.unwrap_or("signed-in"));
    fs::create_dir_all(changed.parent().unwrap()).unwrap();
    // The stand-in's exit status represents a login held by the OS.
    let mut settings = match file {
        Some(_) => Vec::new(),
        None => {
            let status = format!(
                "test \"$1 $2\" = 'login --status' || exit 2\ntest -f '{}'",
                changed.display()
            );
            let mut settings = with_program(path, "agy", &status);
            settings.push(("JDESK_TEST_FAST_SIGN_INS", "1".to_string()));
            settings
        }
    };
    settings.extend([
        ("HOME", path.display().to_string()),
        ("FAKE_AGENT_HOME", path.display().to_string()),
        (
            "CLAUDE_CONFIG_DIR",
            path.join("claude-config").display().to_string(),
        ),
        (
            "CODEX_HOME",
            path.join("codex-config").display().to_string(),
        ),
    ]);
    let mut desk = Desk::open_with(settings);
    desk.client.result("agents.check", json!({ "agent": kind }));
    assert_eq!(choice_of(&mut desk, kind)["is_signed_in"], false);

    let new_script = path.join("new.json");
    fs::write(
        &new_script,
        script_for_plan("Orchard", Some("wide")).to_string(),
    )
    .unwrap();
    fs::rename(new_script, script).unwrap();
    fs::write(changed, "Signed in.").unwrap();

    desk.wait_until(|desk| {
        let choice = choice_of(desk, kind);
        choice["is_signed_in"] == true
            && choice["options"]["models"]
                .as_array()
                .unwrap()
                .iter()
                .any(|model| model["value"] == "wide")
    });
    desk.close();
}
