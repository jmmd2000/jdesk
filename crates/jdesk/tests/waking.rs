//! Chats that sleep and wake, the limit on how many are awake, and a helper that starts again.

// The lint allows `unwrap` in tests, but it can't tell that the helper functions here are test code.
#![allow(clippy::unwrap_used)]

#[path = "common/agent.rs"]
mod agent;
#[path = "common/browser.rs"]
mod browser;
mod common;

use std::fs;
use std::path::PathBuf;
use std::process::Command;
use std::thread;
use std::time::{Duration, Instant, SystemTime};

use agent::{Desk, ends, says, with_program};
use serde_json::{Value, json};
use time::OffsetDateTime;
use tungstenite::Message;

/// A helper that puts a chat to sleep after two seconds.
fn sleepy_desk() -> Desk {
    Desk::open_with(vec![("JDESK_IDLE_MINUTES", "0.033".to_string())])
}

fn wait_for_sleep(desk: &mut Desk) {
    desk.wait_until(|desk| desk.scopes().is_empty());
}

fn two_prompts() -> Value {
    json!({
        "First": [says("One."), ends()],
        "Second": [says("Two."), ends()],
    })
}

#[test]
fn an_idle_chat_sleeps_and_the_next_prompt_wakes_it_in_the_same_session() {
    let mut desk = sleepy_desk();
    let id = desk.start_chat(&json!({ "prompts": two_prompts() }), "First");
    wait_for_sleep(&mut desk);
    assert!(desk.trace_has(&id, "to_agent", "session/close"));
    thread::sleep(Duration::from_millis(300));
    let before = desk.listed("segment")[0].clone();
    let line_count = desk.trace(&id).len();
    assert_eq!(before["next_line"], line_count);

    let params = json!({ "chat_id": id, "text": "Second" });
    desk.client.result("chat.prompt", params);
    desk.wait_for_state(&id, "idle");
    assert_eq!(
        desk.messages(&id),
        ["user: First", "agent: One.", "user: Second", "agent: Two."]
    );
    let after = &desk.listed("segment")[0];
    assert_eq!(
        (&after["id"], &after["session_id"]),
        (&before["id"], &before["session_id"])
    );
    assert_eq!(desk.chat(&id)["trace_whole"], true);
    assert!(desk.trace_has(&id, "to_agent", "session/resume"));
    assert!(desk.trace(&id).len() > line_count);
    desk.close();
}

#[test]
fn a_session_with_an_older_introduction_gets_the_present_one_with_its_next_prompt() {
    let mut desk = sleepy_desk();
    let id = desk.start_chat(&json!({ "prompts": two_prompts() }), "First");
    wait_for_sleep(&mut desk);
    let times_told = |desk: &Desk| {
        let trace = desk.trace(&id);
        let told = trace
            .iter()
            .filter(|line| line.starts_with("to_agent") && line.contains("<system-reminder>"));
        told.count()
    };
    assert_eq!(times_told(&desk), 0);

    let segment = desk.listed("segment")[0]["id"].clone();
    let older = json!({ "introduction": "older" });
    desk.helper
        .write(&[json!({ "table": "segment", "id": segment, "fields": older })]);
    for count in 2..=3 {
        let params = json!({ "chat_id": id, "text": "Second" });
        desk.client.result("chat.prompt", params);
        desk.wait_until(|desk| desk.statuses(&id).len() == count);
        desk.wait_for_state(&id, "idle");
        wait_for_sleep(&mut desk);
        assert_eq!(times_told(&desk), 1);
    }
    let after_first = ["user: Second", "agent: Two."].repeat(2);
    assert_eq!(desk.messages(&id)[2..], after_first);
    desk.close();
}

/// An agent may start a server of its own when the first turn is already under way.
#[test]
fn a_chat_sleeps_with_a_server_that_was_slow_to_start() {
    let mut desk = sleepy_desk();
    let script =
        json!({ "prompts": { "First": [{ "leave_running": 600 }, says("One."), ends()] } });
    desk.start_chat(&script, "First");
    wait_for_sleep(&mut desk);
    assert_eq!(desk.processes(), Vec::<String>::new());
    desk.close();
}

#[test]
fn a_chat_whose_session_is_gone_goes_on_in_a_new_segment() {
    let mut desk = sleepy_desk();
    let script = json!({ "forgets_sessions": true, "prompts": two_prompts() });
    let id = desk.start_chat(&script, "First");
    wait_for_sleep(&mut desk);
    let params = json!({ "chat_id": id, "text": "Second" });
    desk.client.result("chat.prompt", params);
    desk.wait_for_state(&id, "idle");

    let messages = desk.messages(&id);
    assert_eq!(messages[..2], ["user: First", "agent: One."]);
    assert!(messages[2].starts_with("handover: "));
    assert!(messages[2].contains("User:\nFirst\n\nAgent:\nOne."));
    assert_eq!(messages[3..], ["user: Second", "agent: Two."]);
    assert!(desk.trace_has(&id, "to_agent", "User:\\nFirst"));
    let segments = desk.rows(&id, "segment");
    let field =
        |name: &str| -> Vec<Value> { segments.iter().map(|row| row[name].clone()).collect() };
    assert_eq!(field("position"), [1, 2]);
    assert_eq!(field("handover_pending"), [false, false]);
    assert!(segments[0]["ended_at"].is_number() && segments[1]["ended_at"].is_null());
    assert_ne!(segments[0]["session_id"], segments[1]["session_id"]);
    let turns = desk.rows(&id, "turn");
    assert_eq!(turns[1]["segment_id"], segments[1]["id"]);
    assert_eq!(turns[1]["position"], 1);
    desk.close();
}

#[test]
fn a_chat_over_the_limit_takes_the_place_of_the_idle_one_used_least_recently() {
    let mut desk = Desk::open();
    let script = json!({ "prompts": {
        "Hello": [says("Hello."), ends()],
        "Wait": ["wait_for_cancel", ends()],
    }});
    let ids: Vec<String> = (0..3)
        .map(|_| {
            let id = desk.start_chat(&script, "Hello");
            desk.wait_for_state(&id, "idle");
            id
        })
        .collect();
    // The first is used again, so the second is the one used least recently.
    let params = json!({ "chat_id": ids[0], "text": "Hello" });
    desk.client.result("chat.prompt", params);
    desk.wait_for_state(&ids[0], "idle");
    assert_eq!(desk.scopes().len(), 3);

    let fourth = desk.start_chat(&script, "Wait");
    let scopes = desk.scopes().join(" ");
    for (id, is_awake) in [
        (&ids[0], true),
        (&ids[1], false),
        (&ids[2], true),
        (&fourth, true),
    ] {
        assert_eq!(scopes.contains(id), is_awake, "{id} in {scopes}");
    }

    for id in [&ids[0], &ids[2]] {
        let params = json!({ "chat_id": id, "text": "Wait" });
        desk.client.result("chat.prompt", params);
    }
    let folder = desk.folder("one-too-many", &script);
    let params = json!({ "folder": folder, "agent": "claude", "text": "Hello" });
    let refused = desk.client.ask("chat.start", params);
    assert_eq!(refused["error"]["data"]["code"], "live_limit");
    let list = desk.client.result("chats.list", json!({}));
    assert_eq!(agent::rows_of(&list, "chat").len(), 4);
    desk.close();
}

#[test]
fn a_turn_is_cut_short_by_a_crash_of_the_helper_and_the_chat_goes_on() {
    let mut desk = Desk::open();
    let script = json!({ "ignores_closed_input": true, "prompts": {
        "Long": [
            { "update": { "sessionUpdate": "tool_call", "toolCallId": "t-1", "title": "Run it", "status": "in_progress" } },
            says("Working"),
        ],
        "Second": [says("Two."), ends()],
    }});
    let id = desk.start_chat(&script, "Long");
    desk.wait_until(|desk| desk.messages(&id).len() == 2);
    // The text of a reply is saved four times a second.
    thread::sleep(Duration::from_millis(500));
    let next_line = desk.trace(&id).len();
    desk.helper.kill();
    assert_eq!(desk.scopes().len(), 1);

    desk.helper.run();
    desk.client = desk.helper.connect();
    assert_eq!(desk.scopes(), Vec::<String>::new());
    assert_eq!(desk.processes(), Vec::<String>::new());
    assert_eq!(desk.chat(&id)["state"], "idle");
    assert_eq!(desk.statuses(&id), ["cut_short"]);
    assert_eq!(desk.rows(&id, "tool_call")[0]["status"], "cut_short");
    assert_eq!(desk.messages(&id), ["user: Long", "agent: Working"]);

    let params = json!({ "chat_id": id, "text": "Second" });
    desk.client.result("chat.prompt", params);
    desk.wait_for_state(&id, "idle");
    assert_eq!(desk.statuses(&id), ["cut_short", "ended"]);
    // No row of the second run has taken the ID of one of the first.
    assert_eq!(desk.messages(&id).len(), 4);
    let reply = desk.rows(&id, "message")[3]["id"]
        .as_str()
        .unwrap()
        .to_string();
    let number: usize = reply.rsplit('-').nth(1).unwrap().parse().unwrap();
    assert!(number >= next_line, "{reply} is not after line {next_line}");
    assert_eq!(desk.chat(&id)["trace_whole"], true);
    desk.close();
}

#[test]
fn a_scope_that_does_not_stop_at_first_keeps_no_other_and_is_tried_again() {
    let programs = tempfile::tempdir().unwrap();
    // While the file `refuse` is there, the first call that stops a unit fails.
    let refuse = programs.path().join("refuse");
    let body = format!(
        "if [ \"$2\" = stop ] && rm '{}' 2> /dev/null; then echo 'Refused.' >&2; exit 1; fi
         exec /usr/bin/systemctl \"$@\"",
        refuse.display()
    );
    let mut desk = Desk::open_with(with_program(programs.path(), "systemctl", &body));
    let script = json!({ "ignores_closed_input": true, "prompts": two_prompts() });
    for _ in 0..2 {
        let id = desk.start_chat(&script, "First");
        desk.wait_for_state(&id, "idle");
    }
    desk.helper.kill();
    assert_eq!(desk.scopes().len(), 2);
    fs::write(&refuse, "").unwrap();
    desk.helper.run();
    assert_eq!(desk.scopes(), Vec::<String>::new());
    let log = common::log_text(&desk.helper.data());
    assert!(log.contains("Refused."), "{log}");
    assert_eq!(
        log.matches("ended the agents of 1 chats").count(),
        2,
        "{log}"
    );
    desk.close();
}

/// `systemd-run` is slow, as on a busy PC, so the agent has no scope yet when the helper looks for them.
#[test]
fn an_agent_that_is_starting_when_the_helper_stops_does_not_outlive_it() {
    let programs = tempfile::tempdir().unwrap();
    let slow = "sleep 3\nexec /usr/bin/systemd-run \"$@\"";
    let mut desk = Desk::open_with(with_program(programs.path(), "systemd-run", slow));
    let script = json!({ "ignores_closed_input": true, "prompts": two_prompts() });
    let id = desk.start_chat(&script, "First");
    desk.helper.stop();
    thread::sleep(Duration::from_millis(3500));
    assert_eq!(desk.scopes(), Vec::<String>::new());
    assert_eq!(desk.processes(), Vec::<String>::new());

    desk.helper.run();
    desk.client = desk.helper.connect();
    let chat = desk.chat(&id);
    assert_eq!(chat["queue_held_reason"], "start_failed");
    assert_eq!(desk.waiting(&id).len(), 1);
    // The list has the agents asked for their sessions, and the slow program of one can be left for a moment.
    desk.helper.stop();
    thread::sleep(Duration::from_millis(3500));
    desk.close();
}

#[test]
fn a_helper_that_stops_starts_no_chat() {
    let programs = tempfile::tempdir().unwrap();
    let slow = "if [ \"$2\" = stop ]; then sleep 1; fi\nexec /usr/bin/systemctl \"$@\"";
    let mut desk = Desk::open_with(with_program(programs.path(), "systemctl", slow));
    let script = json!({ "ignores_closed_input": true, "prompts": two_prompts() });
    let id = desk.start_chat(&script, "First");
    desk.wait_for_state(&id, "idle");
    let folder = desk.folder("late", &script);
    let process = desk.helper.process.as_ref().unwrap().id().to_string();
    assert!(
        Command::new("kill")
            .arg(process)
            .status()
            .unwrap()
            .success()
    );
    thread::sleep(Duration::from_millis(300));

    let params = json!({ "folder": folder, "agent": "claude", "text": "First" });
    let refused = desk.client.ask("chat.start", params);
    assert_eq!(refused["error"]["message"], "the helper is stopping");
    let status = desk.helper.process.take().unwrap().wait().unwrap();
    assert!(status.success());
    desk.close();
}

#[test]
fn a_stop_of_the_helper_ends_the_agents_and_saves_their_turns_as_cut_short() {
    let mut desk = Desk::open();
    let script = json!({ "prompts": { "Wait": [says("Waiting."), "wait_for_cancel"] } });
    let id = desk.start_chat(&script, "Wait");
    desk.wait_until(|desk| desk.messages(&id).len() == 2);
    desk.helper.stop();
    assert_eq!(desk.scopes(), Vec::<String>::new());
    // The chat's trace is put away, as after any sleep.
    let trace = desk.helper.data().join("trace").join(&id);
    let files: Vec<PathBuf> = fs::read_dir(trace)
        .unwrap()
        .map(|file| file.unwrap().path())
        .collect();
    assert_eq!(files.len(), 1);
    assert!(files[0].extension().unwrap() == "zst", "{files:?}");

    desk.helper.run();
    desk.client = desk.helper.connect();
    assert_eq!(desk.statuses(&id), ["cut_short"]);
    desk.close();
}

/// The backup opens a pipe that nobody reads, so it waits for ever.
#[test]
fn a_backup_that_hangs_holds_up_no_chat_and_no_stop() {
    let backup = tempfile::tempdir().unwrap();
    let day = Duration::from_secs(24 * 60 * 60);
    for time in [SystemTime::now(), SystemTime::now() + day] {
        let date = OffsetDateTime::from(time).date();
        let pipe = backup.path().join(format!("{date}.partial"));
        assert!(Command::new("mkfifo").arg(pipe).status().unwrap().success());
    }
    let folder = backup.path().display().to_string();
    let mut desk = Desk::open_with(vec![("JDESK_BACKUP", folder)]);
    let staging = desk.helper.data().join("backups/staging.sqlite");
    desk.wait_until(|_| staging.exists());

    let id = desk.start_chat(&json!({ "prompts": two_prompts() }), "First");
    desk.wait_for_state(&id, "idle");
    let asked_at = Instant::now();
    desk.helper.stop();
    assert!(asked_at.elapsed() < Duration::from_secs(15));
    desk.close();
}

#[test]
fn a_chat_is_seen_up_to_a_number_that_never_goes_down() {
    let mut desk = Desk::open();
    let id = desk.start_chat(&json!({ "prompts": two_prompts() }), "First");
    desk.wait_for_state(&id, "idle");
    let newest = desk.chat(&id)["change"].as_i64().unwrap();
    for (change, expected) in [(newest, newest), (1, newest), (newest + 1000, newest + 1)] {
        let params = json!({ "chat_id": id, "change": change });
        desk.client.result("chat.seen", params);
        assert_eq!(desk.chat(&id)["seen_change"], expected);
    }
    let unknown = desk
        .client
        .ask("chat.seen", json!({ "chat_id": "none", "change": 1 }));
    assert_eq!(unknown["error"]["data"]["code"], "unknown_chat");
    desk.close();
}

#[test]
fn a_chat_that_can_not_start_is_not_saved() {
    let mut desk = Desk::open();
    let params = json!({ "folder": "/no/such/folder", "agent": "claude", "text": "Hello" });
    let missing = desk.client.ask("chat.start", params);
    assert_eq!(missing["error"]["data"]["code"], "folder_missing");
    let folder = desk.folder("work", &json!({}));
    let params = json!({ "folder": folder, "agent": "claude", "text": " \n" });
    assert_eq!(
        desk.client.ask("chat.start", params)["error"]["data"]["code"],
        "bad_params"
    );
    let list = desk.client.result("chats.list", json!({}));
    assert_eq!(list["rows"], json!([]));
    desk.close();
}

#[test]
fn the_agents_list_has_what_each_agent_offered_last() {
    let mut desk = Desk::open();
    let before = desk.client.result("agents.list", json!({}));
    let kinds: Vec<&Value> = before["agents"]
        .as_array()
        .unwrap()
        .iter()
        .map(|agent| &agent["agent"])
        .collect();
    assert_eq!(kinds, ["claude", "codex", "antigravity"]);
    let nothing_yet = json!({
        "agent": "claude", "is_available": true, "plan": null, "version": null, "is_signed_in": null, "sign_in_command": "claude auth login", "commands": [], "model": null, "effort": null, "mode": "default",
        "options": { "models": [], "efforts": [], "modes": [] },
    });
    assert_eq!(before["agents"][0], nothing_yet);

    let commands =
        json!([{ "name": "review", "description": "Reviews", "input": { "hint": "[number]" } }]);
    let script = json!({ "commands": commands, "prompts": two_prompts() });
    let id = desk.start_chat(&script, "First");
    let chat = desk.wait_for_state(&id, "idle");
    // The agent's own choices, and the mode in which it asks.
    assert_eq!(
        [&chat["model"], &chat["effort"], &chat["mode"]],
        ["small", "low", "default"]
    );

    let after = desk.client.result("agents.list", json!({}));
    let claude = &after["agents"][0];
    let choice = |value: &str| json!({ "value": value, "name": value.to_uppercase() });
    assert_eq!(
        claude["options"]["models"],
        json!([choice("small"), choice("large"), choice("tiny")])
    );
    assert_eq!(
        claude["options"]["efforts"],
        json!([choice("low"), choice("high")])
    );
    assert_eq!(
        claude["options"]["modes"],
        json!([choice("free"), choice("default"), choice("plan")])
    );
    let mut command = commands[0].clone();
    command["source"] = json!("agent");
    assert_eq!(claude["commands"], json!([command]));
    assert_eq!(
        [&claude["model"], &claude["effort"], &claude["mode"]],
        ["small", "low", "default"]
    );
    desk.close();
}

#[test]
fn an_option_goes_to_a_chat_that_is_awake_and_waits_for_one_that_sleeps() {
    let mut desk = sleepy_desk();
    let id = desk.start_chat(&json!({ "prompts": two_prompts() }), "First");
    let set = |desk: &mut Desk, option: &str, value: &str| {
        let params = json!({ "chat_id": id, "option": option, "value": value });
        desk.client.ask("chat.setOption", params)
    };
    // The chat may still be starting.
    assert_eq!(set(&mut desk, "effort", "high")["result"], json!({}));
    assert_eq!(set(&mut desk, "mode", "plan")["result"], json!({}));
    let refused = set(&mut desk, "model", "huge");
    assert_eq!(refused["error"]["data"]["code"], "option_refused");
    let chat = desk.wait_for_state(&id, "idle");
    assert_eq!(
        [&chat["model"], &chat["effort"], &chat["mode"]],
        ["small", "high", "plan"]
    );
    assert!(desk.trace_has(&id, "to_agent", "\"configId\":\"reasoning_effort\""));

    wait_for_sleep(&mut desk);
    let refused = set(&mut desk, "model", "huge");
    assert_eq!(refused["error"]["data"]["code"], "bad_params");
    // This model has no effort levels, so the one that was set is left out.
    assert_eq!(set(&mut desk, "model", "tiny")["result"], json!({}));
    assert_eq!(desk.chat(&id)["model"], "tiny");
    assert!(!desk.trace_has(&id, "to_agent", "tiny"));
    let params = json!({ "chat_id": id, "text": "Second" });
    desk.client.result("chat.prompt", params);
    desk.wait_for_state(&id, "idle");
    assert_eq!(desk.messages(&id)[3], "agent: Two.");
    assert!(desk.trace_has(&id, "to_agent", "\"value\":\"tiny\""));
    assert_eq!(desk.chat(&id)["mode"], "plan");
    assert_eq!(desk.listed("segment")[0]["options"]["efforts"], json!([]));
    desk.close();
}

#[test]
fn an_agent_that_does_not_answer_holds_up_no_other_request_of_the_client() {
    let mut desk = Desk::open();
    let script = json!({ "ignores_options": true, "prompts": two_prompts() });
    let id = desk.start_chat(&script, "First");
    desk.wait_for_state(&id, "idle");

    let params = json!({ "chat_id": id, "option": "model", "value": "large" });
    let slow =
        json!({ "jsonrpc": "2.0", "id": "slow", "method": "chat.setOption", "params": params });
    let socket = &mut desk.client.socket;
    socket.send(Message::text(slow.to_string())).unwrap();
    let params = json!({ "chat_id": id, "text": "Second" });
    desk.client.result("chat.prompt", params);
    let mut methods = Vec::new();
    let reply = loop {
        let message = desk.client.next().unwrap();
        if message["id"] == "slow" {
            break message;
        }
        methods.push(message["method"].as_str().unwrap().to_string());
    };
    assert_eq!(reply["error"]["data"]["code"], "option_refused");
    for method in ["changed", "stream", "heartbeat"] {
        assert!(methods.iter().any(|one| one == method), "no {method}");
    }
    desk.close();
}

#[test]
fn a_chat_that_can_not_start_does_not_take_over_the_mode_its_agent_opens_with() {
    let mut desk = Desk::open();
    let script = json!({ "refuses_mode": true, "prompts": { "Hello": [ends()] } });
    let id = desk.start_chat(&script, "Hello");
    desk.wait_for_chat(&id, |chat| chat["queue_held"] == true);
    assert_eq!(desk.chat(&id)["mode"], Value::Null);
    desk.close();
}
