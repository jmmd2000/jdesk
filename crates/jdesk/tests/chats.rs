//! Runs chats against the fake agent, through the API of a running helper.

// The lint allows `unwrap` in tests, but it can't tell that the helper functions here are test code.
#![allow(clippy::unwrap_used)]

#[path = "common/agent.rs"]
mod agent;
#[path = "common/browser.rs"]
mod browser;
mod common;

use std::thread;
use std::time::Duration;

use agent::{Desk, ends, fake_agent, says, with_program};
use serde_json::{Value, json};

#[test]
fn a_reply_arrives_word_by_word_and_is_kept() {
    let mut desk = Desk::open();
    let script = json!({ "prompts": { "Count": [
        says("One "), { "wait": 400 }, says("two "), says("three."),
        { "end": { "stopReason": "end_turn", "usage": { "totalTokens": 12 } } },
    ]}});
    let id = desk.start_chat(&script, "Count");

    let mut row_text: Option<String> = None;
    let mut streamed = Vec::new();
    loop {
        let message = desk.client.next().unwrap();
        let params = &message["params"];
        if message["method"] == "stream" {
            // The row came first.
            assert!(row_text.is_some());
            streamed.push((params["offset"].clone(), params["text"].clone()));
        }
        for row in params["rows"].as_array().unwrap_or(&Vec::new()) {
            let reply = &row["row"];
            if row["table"] == "message" && reply["role"] == "agent" {
                row_text = Some(reply["text"].as_str().unwrap().to_string());
            }
        }
        let has_ended = |row: &Value| row["table"] == "turn" && row["row"]["status"] == "ended";
        if params["rows"]
            .as_array()
            .is_some_and(|rows| rows.iter().any(has_ended))
        {
            break;
        }
    }
    let expected = [(0, "One "), (4, "two "), (8, "three.")];
    assert_eq!(
        streamed,
        expected.map(|(offset, text)| (json!(offset), json!(text)))
    );

    desk.wait_for_state(&id, "idle");
    assert_eq!(desk.messages(&id), ["user: Count", "agent: One two three."]);
    let usage = &desk.rows(&id, "usage")[0];
    assert_eq!(usage["tokens"]["total"]["totalTokens"], 12);
    let segment = &desk.listed("segment")[0];
    assert_eq!(segment["adapter_version"], "0.0.0");
    assert!(
        segment["session_id"]
            .as_str()
            .unwrap()
            .starts_with("session-")
    );

    // Each line is there, in both directions, and so is what the helper did by itself.
    for (direction, text) in [
        ("to_agent", "\"method\":\"initialize\""),
        (
            "to_agent",
            "\"fs\":{\"readTextFile\":false,\"writeTextFile\":false},\"terminal\":false",
        ),
        ("to_agent", "\"modeId\":\"default\""),
        ("from_agent", "three."),
        ("helper", "StartAsked"),
        ("helper", "PromptSubmitted"),
    ] {
        assert!(desk.trace_has(&id, direction, text), "{direction} {text}");
    }
    desk.close();
}

#[test]
fn a_new_chat_reaches_the_client_before_the_reply_that_names_it() {
    let mut desk = Desk::open();
    let script = json!({ "prompts": { "Hello": [ends()] } });
    let folder = desk.folder("work", &script);
    let params = json!({ "folder": folder, "agent": "claude", "text": "Hello" });
    let (reply, rows) = desk.client.ask_and_hear("chat.start", params);
    let id = &reply["result"]["chat_id"];
    assert!(id.is_string());
    let is_new_chat = |row: &Value| row["table"] == "chat" && row["row"]["id"] == *id;
    assert!(rows.iter().any(is_new_chat), "{rows:?}");
    // A client gets no row of the queue's own table.
    let tables: Vec<&str> = rows
        .iter()
        .map(|row| row["table"].as_str().unwrap())
        .collect();
    assert!(!tables.contains(&"queued_prompt"), "{tables:?}");
    let id = id.as_str().unwrap().to_string();
    desk.wait_for_state(&id, "idle");
    desk.close();
}

fn error_code(reply: &Value) -> &str {
    reply["error"]["data"]["code"].as_str().unwrap_or("none")
}

#[test]
fn the_first_of_two_clients_answers_an_approval() {
    let mut desk = Desk::open();
    let script = json!({ "prompts": { "Write": [
        { "update": { "sessionUpdate": "tool_call", "toolCallId": "t-1", "title": "Write list.txt", "kind": "edit",
            "locations": [{ "path": "/work/list.txt" }] } },
        { "ask": { "method": "session/request_permission", "params": {
            "toolCall": { "toolCallId": "t-1" },
            "options": [
                { "optionId": "yes", "name": "Allow", "kind": "allow_once" },
                { "optionId": "no", "name": "Refuse", "kind": "reject_once" },
            ],
        }}},
        { "update": { "sessionUpdate": "tool_call_update", "toolCallId": "t-1", "status": "completed" } },
        ends(),
    ]}});
    let id = desk.start_chat(&script, "Write");
    let chat = desk.wait_for_state(&id, "approval");
    assert_eq!(chat["activity"], "Write list.txt");
    assert_eq!(chat["agent"], "claude");
    let approval = desk.listed("approval")[0].clone();
    assert_eq!(
        [&approval["kind"], &approval["title"], &approval["command"]],
        [&json!("edit"), &json!("Write list.txt"), &Value::Null]
    );
    assert_eq!(approval["locations"], json!(["/work/list.txt"]));
    let answer = |option: &str| json!({ "id": approval["id"], "option_id": option });

    let mut other_client = desk.helper.connect();
    let unknown = other_client.ask("approval.answer", answer("maybe"));
    assert_eq!(error_code(&unknown), "bad_params");
    desk.client.result("approval.answer", answer("yes"));
    let second = other_client.ask("approval.answer", answer("no"));
    assert_eq!(error_code(&second), "already_answered");

    desk.wait_for_state(&id, "idle");
    let answered = &desk.rows(&id, "approval")[0];
    assert_eq!(answered["answer"], "yes");
    assert_eq!(
        answered["tool_call_id"],
        desk.rows(&id, "tool_call")[0]["id"]
    );
    let said = r#"agent: The answer is {"outcome":{"outcome":"selected","optionId":"yes"}}."#;
    assert_eq!(desk.messages(&id), ["user: Write", said]);
    assert!(desk.trace_has(&id, "to_agent", "\"optionId\":\"yes\""));
    assert!(!desk.trace_has(&id, "to_agent", "\"optionId\":\"no\""));
    desk.close();
}

#[test]
fn a_question_gets_the_values_of_its_form() {
    let mut desk = Desk::open();
    let form = json!({ "type": "object", "properties": {
        "size": { "type": "string" }, "colour": { "type": "string" }, "age": { "type": "number" },
    }});
    let script = json!({ "prompts": { "Paint": [
        { "ask": { "method": "elicitation/create", "params": {
            "message": "Which colour?", "requestedSchema": form,
        }}},
        ends(),
    ]}});
    let id = desk.start_chat(&script, "Paint");
    desk.wait_for_state(&id, "question");
    let question = desk.listed("question")[0].clone();
    assert_eq!(question["message"], "Which colour?");
    // The form's fields keep their order.
    assert_eq!(question["options"].to_string(), form.to_string());

    let answer = json!({ "action": "accept", "content": { "colour": "Blue" } });
    let params = json!({ "id": question["id"], "answer": answer });
    desk.client.result("question.answer", params);
    desk.wait_for_state(&id, "idle");
    assert_eq!(desk.rows(&id, "question")[0]["answer"], answer);
    assert_eq!(
        desk.messages(&id)[1],
        format!("agent: The answer is {answer}.")
    );
    desk.close();
}

#[test]
fn a_turn_that_fails_holds_the_queue_until_it_is_released() {
    for (last_step, stop_reason, error) in [
        (
            json!({ "fail": { "code": -32603, "message": "The list is locked" } }),
            Value::Null,
            json!("The list is locked"),
        ),
        (
            json!({ "fail": { "code": -32603, "message": "Limit reached", "data": "It resets at 18:00" } }),
            Value::Null,
            json!("Limit reached: It resets at 18:00"),
        ),
        (
            json!({ "end": { "stopReason": "refusal" } }),
            json!("refusal"),
            Value::Null,
        ),
    ] {
        let mut desk = Desk::open();
        let script = json!({ "prompts": {
            "Sort": [says("Sorting."), { "wait": 500 }, last_step],
            "Print": [says("Printed."), ends()],
        }});
        let id = desk.start_chat(&script, "Sort");
        for text in ["Print", "Shred"] {
            let params = json!({ "chat_id": id, "text": text });
            desk.client.result("chat.prompt", params);
        }
        let chat = desk.wait_for_chat(&id, |chat| chat["queue_held"] == true);
        assert_eq!(chat["queue_held_reason"], "turn_failed");
        assert_eq!(chat["state"], "idle");
        let turn = &desk.rows(&id, "turn")[0];
        assert_eq!(turn["status"], "failed");
        assert_eq!(
            (&turn["stop_reason"], &turn["error"]),
            (&stop_reason, &error)
        );

        let texts: Vec<Value> = desk
            .waiting(&id)
            .iter()
            .map(|prompt| prompt["text"].clone())
            .collect();
        assert_eq!(texts, ["Print", "Shred"]);
        assert_eq!(chat["turn_started_at"], Value::Null);
        let shred = desk.waiting(&id)[1]["id"].clone();
        let remove = json!({ "chat_id": id, "prompt_id": shred });
        desk.client.result("chat.removePrompt", remove.clone());
        let again = desk.client.ask("chat.removePrompt", remove);
        assert_eq!(error_code(&again), "not_queued");
        assert_eq!(desk.waiting(&id).len(), 1);

        desk.client
            .result("chat.releaseQueue", json!({ "chat_id": id }));
        desk.wait_for_state(&id, "idle");
        assert_eq!(
            desk.messages(&id),
            [
                "user: Sort",
                "agent: Sorting.",
                "user: Print",
                "agent: Printed."
            ]
        );
        assert_eq!(desk.statuses(&id), ["failed", "ended"]);
        desk.close();
    }
}

#[test]
fn a_prompt_sent_while_a_turn_runs_goes_out_after_it() {
    let mut desk = Desk::open();
    let script = json!({ "prompts": {
        "First": [{ "wait": 500 }, says("One."), ends()],
        "Second": [says("Two."), ends()],
    }});
    let id = desk.start_chat(&script, "First");
    let params = json!({ "chat_id": id, "text": "Second" });
    desk.client.result("chat.prompt", params);
    let waiting = desk.waiting(&id);
    assert_eq!(waiting.last().unwrap()["text"], "Second");
    let running = desk.wait_for_chat(&id, |chat| chat["turn_started_at"].is_i64());
    let turn = desk.rows(&id, "turn")[0].clone();
    assert_eq!(running["turn_started_at"], turn["started_at"]);

    desk.wait_for_state(&id, "idle");
    assert_eq!(
        desk.messages(&id),
        ["user: First", "agent: One.", "user: Second", "agent: Two."]
    );
    assert_eq!(desk.waiting(&id), Vec::<Value>::new());
    desk.close();
}

#[test]
fn an_agent_that_crashes_in_a_turn_is_started_again_by_the_next_prompt() {
    let mut desk = Desk::open();
    let script = json!({ "prompts": {
        "Fall over": [says("Going"), { "exit": 3 }],
        "Go on": [says("Back."), ends()],
    }});
    let id = desk.start_chat(&script, "Fall over");
    desk.wait_for_chat(&id, |chat| chat["state"] == "idle");
    assert_eq!(desk.statuses(&id), ["cut_short"]);
    assert_eq!(desk.scopes(), Vec::<String>::new());
    let reply = &desk.rows(&id, "message")[1];
    assert_eq!(
        (&reply["text"], &reply["final"]),
        (&json!("Going"), &json!(true))
    );

    let params = json!({ "chat_id": id, "text": "Go on" });
    desk.client.result("chat.prompt", params);
    desk.wait_for_state(&id, "idle");
    assert_eq!(desk.statuses(&id), ["cut_short", "ended"]);
    assert_eq!(desk.messages(&id)[3], "agent: Back.");
    assert!(desk.trace_has(&id, "helper", "\"code\":3"));
    desk.close();
}

#[test]
fn an_agent_is_ended_and_its_place_is_free_when_the_end_of_its_turn_can_not_be_saved() {
    let mut desk = Desk::open();
    let script = json!({ "prompts": {
        "Fall over": [{ "leave_running": 600 }, says("Going"), { "wait": 1000 }, { "exit": 3 }],
        "Go on": [says("Back."), ends()],
    }});
    let id = desk.start_chat(&script, "Fall over");
    desk.wait_until(|desk| desk.messages(&id).len() == 2);
    let refuse = "CREATE TRIGGER refuse BEFORE UPDATE ON turn WHEN NEW.status = 'cut_short'
                  BEGIN SELECT RAISE(ABORT, 'refused'); END";
    desk.database().execute_batch(refuse).unwrap();

    desk.wait_until(|desk| desk.status().contains("Chats awake    0"));
    assert_eq!(desk.scopes(), Vec::<String>::new());
    assert_eq!(desk.processes(), Vec::<String>::new());

    desk.database()
        .execute_batch("DROP TRIGGER refuse")
        .unwrap();
    let params = json!({ "chat_id": id, "text": "Go on" });
    desk.client.result("chat.prompt", params);
    desk.wait_until(|desk| desk.messages(&id).len() == 4);
    assert!(
        desk.close_and_read_log()
            .contains("could not save what a chat did")
    );
}

#[test]
fn the_last_lines_of_an_agent_are_kept_when_the_chat_is_behind() {
    let mut desk = Desk::open();
    // More than may wait for the chat, and few enough for the agent to write them all and exit.
    let count = 450;
    let mut steps = vec![says("Start "), json!({ "wait": 1000 })];
    steps.extend(vec![says("on "); count]);
    steps.push(json!({ "exit": 3 }));
    let id = desk.start_chat(&json!({ "prompts": { "Go": steps } }), "Go");
    desk.wait_until(|desk| desk.messages(&id).len() == 2);
    let database = desk.database();
    database.execute_batch("BEGIN IMMEDIATE").unwrap();
    thread::sleep(Duration::from_millis(3500));
    database.execute_batch("ROLLBACK").unwrap();

    let chat = desk.wait_for_state(&id, "idle");
    let text = format!("agent: Start {}", "on ".repeat(count));
    assert_eq!(desk.messages(&id)[1], text);
    let is_piece = |line: &String| line.starts_with("from_agent") && line.contains("\"on \"");
    let trace = desk.trace(&id);
    assert_eq!(trace.iter().filter(|line| is_piece(line)).count(), count);
    assert_eq!(chat["trace_whole"], true);
    desk.close();
}

/// The upkeep writes too, and on a slow disk the end of one small write can take long.
#[test]
fn a_turn_goes_on_when_another_connection_writes_for_long() {
    let mut desk = Desk::open();
    let call = json!({ "update": {
        "sessionUpdate": "tool_call", "toolCallId": "t-1", "title": "Run it", "status": "completed",
    }});
    let script = json!({ "prompts": { "Go": [says("One."), { "wait": 1500 }, call, ends()] } });
    let id = desk.start_chat(&script, "Go");
    desk.wait_until(|desk| desk.messages(&id).len() == 2);
    // The text of a reply is saved four times a second.
    thread::sleep(Duration::from_millis(500));
    let database = desk.database();
    database.execute_batch("BEGIN IMMEDIATE").unwrap();
    thread::sleep(Duration::from_secs(7));
    database.execute_batch("ROLLBACK").unwrap();

    desk.wait_until(|desk| desk.statuses(&id) != ["running"]);
    assert_eq!(desk.statuses(&id), ["ended"]);
    assert_eq!(desk.rows(&id, "tool_call").len(), 1);
    desk.close();
}

#[test]
fn an_agent_whose_scope_is_not_there_yet_is_ended_too() {
    let programs = tempfile::tempdir().unwrap();
    let slow = "sleep 1\nexec /usr/bin/systemd-run \"$@\"";
    let mut desk = Desk::open_with(with_program(programs.path(), "systemd-run", slow));
    let refuse = "CREATE TRIGGER refuse BEFORE UPDATE ON chat WHEN NEW.state = 'starting'
                  BEGIN SELECT RAISE(ABORT, 'refused'); END";
    desk.database().execute_batch(refuse).unwrap();
    let script = json!({ "ignores_closed_input": true, "prompts": {} });
    desk.start_chat(&script, "Hello");
    assert!(desk.status().contains("Chats awake    0"));
    thread::sleep(Duration::from_secs(2));
    assert_eq!(desk.scopes(), Vec::<String>::new());
    assert_eq!(desk.processes(), Vec::<String>::new());
    desk.close_and_read_log();
}

#[test]
fn the_log_tells_of_an_agent_that_had_to_be_killed() {
    let programs = tempfile::tempdir().unwrap();
    // A signal that is ignored stays ignored in the program that takes the shell's place.
    let body = format!("trap '' TERM\nexec '{}'", fake_agent());
    with_program(programs.path(), "stubborn-agent", &body);
    let stubborn = programs.path().join("stubborn-agent").display().to_string();
    let settings = vec![
        ("JDESK_FAKE_AGENT", stubborn),
        ("JDESK_IDLE_MINUTES", "0.033".to_string()),
    ];
    let mut desk = Desk::open_as_set(settings, Duration::from_secs(30));
    let prompts = json!({ "Hello": [says("Hello."), ends()] });
    let ids = [true, false].map(|ignores| {
        let script = json!({ "ignores_closed_input": ignores, "prompts": prompts });
        let id = desk.start_chat(&script, "Hello");
        desk.wait_until(|desk| desk.statuses(&id) == ["ended"]);
        id
    });
    // A sleep closes the agent's input first, and only one of the two then ends by itself.
    desk.wait_until(|desk| desk.scopes().is_empty());
    let log = desk.close_and_read_log();
    let was_killed = |id: &String| {
        log.lines()
            .any(|line| line.contains("SIGKILL") && line.contains(id.as_str()))
    };
    assert_eq!(ids.each_ref().map(was_killed), [true, false], "{log}");
}

#[test]
fn a_start_that_fails_says_why_and_keeps_the_prompt() {
    for (script, reason) in [
        (
            json!({ "exit_at_start": 3 }),
            "The agent stopped with exit code 3.",
        ),
        (
            json!({ "sign_in": "unauthenticated" }),
            "Claude is not signed in. Run `claude auth login` in a terminal, then try again.",
        ),
        (
            json!({ "refuses_mode": true, "prompts": { "Hello": [ends()] } }),
            "The agent refused the mode default: There is no such mode",
        ),
    ] {
        let mut desk = Desk::open();
        let id = desk.start_chat(&script, "Hello");
        let chat = desk.wait_for_chat(&id, |chat| chat["queue_held"] == true);
        assert_eq!(chat["last_error"], reason);
        assert_eq!(chat["queue_held_reason"], "start_failed");
        assert_eq!(chat["state"], "idle");
        assert_eq!(desk.waiting(&id)[0]["text"], "Hello");
        assert!(!desk.trace_has(&id, "to_agent", "session/prompt"));
        desk.close();
    }
}

#[test]
fn an_update_of_an_unknown_kind_is_kept_and_harms_nothing() {
    let mut desk = Desk::open();
    let script = json!({ "prompts": { "Hello": [
        { "update": { "sessionUpdate": "weather_update", "sky": { "now": "grey" } } },
        says("Hello."),
        ends(),
    ]}});
    let id = desk.start_chat(&script, "Hello");
    desk.wait_for_state(&id, "idle");
    assert_eq!(desk.messages(&id), ["user: Hello", "agent: Hello."]);
    let kept = &desk.rows(&id, "turn")[0]["extra"]["updates"]["weather_update"];
    assert_eq!(*kept, json!([{ "sky": { "now": "grey" } }]));
    assert!(desk.trace_has(&id, "from_agent", "weather_update"));
    desk.close();
}

#[test]
fn a_message_with_no_turn_open_makes_a_late_turn_that_silence_ends() {
    let mut desk = Desk::open();
    let script = json!({ "prompts": { "Watch": [
        says("Watching."), ends(), { "wait": 300 }, says("It has changed."),
    ]}});
    // Claude would mark the end.
    let id = desk.start_chat_with("codex", &script, "Watch");
    desk.wait_until(|desk| desk.statuses(&id) == ["ended", "ended"]);
    let turns = desk.rows(&id, "turn");
    assert_eq!(
        (&turns[0]["kind"], &turns[1]["kind"]),
        (&json!("prompt"), &json!("late"))
    );
    assert_eq!(desk.messages(&id)[2], "agent: It has changed.");
    desk.close();
}

#[test]
fn a_cancel_that_the_agent_obeys_ends_the_turn_and_holds_the_queue() {
    let mut desk = Desk::open();
    let script = json!({ "prompts": {
        "Count": [says("One"), "wait_for_cancel", { "end": { "stopReason": "cancelled" } }],
        "Print": [ends()],
    }});
    let id = desk.start_chat(&script, "Count");
    desk.wait_for_chat(&id, |chat| chat["state"] == "working");
    desk.wait_until(|desk| desk.messages(&id).len() == 2);
    let params = json!({ "chat_id": id, "text": "Print" });
    desk.client.result("chat.prompt", params);

    let turn_id = desk.rows(&id, "turn")[0]["id"].clone();
    for (wrong, code) in [("another turn", "not_running"), ("", "not_running")] {
        let turn_id = (!wrong.is_empty()).then_some(wrong);
        let params = json!({ "chat_id": id, "turn_id": turn_id });
        assert_eq!(error_code(&desk.client.ask("chat.cancel", params)), code);
    }
    let cancel = json!({ "chat_id": id, "turn_id": turn_id });
    desk.client.result("chat.cancel", cancel.clone());

    let chat = desk.wait_for_chat(&id, |chat| chat["queue_held"] == true);
    assert_eq!(chat["queue_held_reason"], "cancelled");
    let turn = &desk.rows(&id, "turn")[0];
    assert_eq!(turn["status"], "cancelled");
    assert_eq!(turn["cancel_step"], "cancel_sent");
    assert_eq!(
        error_code(&desk.client.ask("chat.cancel", cancel)),
        "not_running"
    );
    desk.close();
}

#[test]
fn a_turn_that_never_returns_stalls_and_a_cancel_it_ignores_ends_the_scope() {
    let mut desk = Desk::open_with(vec![("JDESK_STALL_MINUTES", "0.03".to_string())]);
    let script = json!({
        "ignores_closed_input": true,
        "prompts": { "Think": [says("Hm.")] },
    });
    let id = desk.start_chat(&script, "Think");
    desk.wait_until(|desk| {
        let turns = desk.rows(&id, "turn");
        turns.first().is_some_and(|turn| turn["stalled"] == true)
    });
    assert_eq!(desk.scopes().len(), 1);
    assert_eq!(desk.out_of_memory_scores(), ["800"]);
    assert!(desk.status().contains(&format!("working  {id}")));

    let turn_id = desk.rows(&id, "turn")[0]["id"].clone();
    let params = json!({ "chat_id": id, "turn_id": turn_id });
    desk.client.result("chat.cancel", params);
    assert_eq!(desk.chat(&id)["state"], "stopping");
    desk.wait_for_state(&id, "idle");
    let turn = &desk.rows(&id, "turn")[0];
    assert_eq!(turn["status"], "cancelled");
    assert_eq!(turn["cancel_step"], "input_closed");
    assert_eq!(turn["stalled"], false);
    assert_eq!(desk.scopes(), Vec::<String>::new());
    assert_eq!(desk.processes(), Vec::<String>::new());
    assert!(desk.trace_has(&id, "to_agent", "session/cancel"));
    desk.close();
}

#[test]
fn a_command_left_in_the_background_keeps_the_chat_working_until_it_ends() {
    let mut desk = Desk::open();
    let runs = json!({ "update": { "sessionUpdate": "tool_call", "toolCallId": "t-1", "title": "Run it" } });
    let script = json!({ "prompts": {
        "Build": [runs, { "wait": 300 }, { "leave_running": 4 }, says("Building."), ends()],
        "Serve": [runs, { "wait": 300 }, { "leave_running": 600 }, says("Serving."), ends()],
    }});
    let id = desk.start_chat(&script, "Build");
    desk.wait_until(|desk| desk.statuses(&id) == ["ended"]);
    // The scope is looked at once a second.
    thread::sleep(Duration::from_millis(2500));
    assert_eq!(desk.chat(&id)["state"], "working");
    desk.wait_for_state(&id, "idle");
    assert_eq!(desk.scopes().len(), 1);

    let params = json!({ "chat_id": id, "text": "Serve" });
    desk.client.result("chat.prompt", params);
    desk.wait_until(|desk| desk.statuses(&id) == ["ended", "ended"]);
    thread::sleep(Duration::from_millis(2500));
    assert_eq!(desk.chat(&id)["state"], "working");
    let params = json!({ "chat_id": id, "turn_id": null });
    desk.client.result("chat.cancel", params);
    assert_eq!(desk.chat(&id)["state"], "idle");
    assert_eq!(desk.scopes(), Vec::<String>::new());
    assert_eq!(desk.processes(), Vec::<String>::new());
    desk.close();
}

#[test]
fn the_row_of_a_subagent_has_its_answer_also_when_that_comes_after_its_end() {
    let mut desk = Desk::open();
    let state = |state: &str| {
        json!({ "update": {
            "sessionUpdate": "subagent_update", "sessionId": "child", "state": { "state": state },
        }})
    };
    let passed_on = |from: &str, to: &str, text: &str| {
        json!({ "notify": { "method": "session/update", "params": { "sessionId": "child", "update": {
            "sessionUpdate": "session_message", "senderSessionId": from, "recipientSessionId": to,
            "content": [{ "type": "text", "text": text }], "messageId": text,
        }}}})
    };
    let script = json!({ "prompts": { "Count": [
        state("running"), passed_on("main", "child", "Count the jars"), state("idle"),
        passed_on("child", "main", "Twelve jars"), says("They are counted."), ends(),
    ]}});
    let id = desk.start_chat(&script, "Count");
    desk.wait_until(|desk| desk.statuses(&id) == ["ended"]);
    let missed = desk.client.result("changes.since", json!({ "change": 0 }));
    let whole = desk
        .client
        .result("chat.subagents", json!({ "chat_id": id }));
    for reply in [missed, whole] {
        let subagent = &agent::rows_of(&reply, "subagent")[0];
        assert_eq!(
            (&subagent["prompt_start"], &subagent["answer_start"]),
            (&json!("Count the jars"), &json!("Twelve jars"))
        );
        let turn = &agent::rows_of(&reply, "turn")[0];
        assert_eq!(turn["prompt_start"], "Count");
    }
    desk.close();
}

#[test]
fn a_subagent_left_at_work_keeps_the_chat_working_until_it_ends() {
    let mut desk = Desk::open();
    let news = |state: &str| {
        json!({ "update": {
            "sessionUpdate": "subagent_update", "sessionId": "child", "state": { "state": state },
        }})
    };
    let script = json!({ "prompts": { "Look": [
        news("running"), says("It looks."), ends(), { "wait": 2500 }, news("idle"),
    ]}});
    let id = desk.start_chat(&script, "Look");
    desk.wait_until(|desk| desk.statuses(&id) == ["ended"]);
    assert_eq!(desk.chat(&id)["state"], "working");
    desk.wait_for_state(&id, "idle");
    assert_eq!(desk.rows(&id, "subagent")[0]["state"], "idle");
    assert_eq!(desk.statuses(&id), ["ended"]);
    desk.close();
}

#[test]
fn the_usage_has_the_plans_figures_and_what_the_chat_used() {
    let mut desk = Desk::open();
    let nothing = desk.client.result("usage.get", json!({ "chat_id": null }));
    assert_eq!(nothing, json!({ "quota": [], "chat": null }));

    let meters = json!([{ "meterId": "week", "label": "Weekly limit", "usedPercent": 64, "window": "P7D", "resetsAt": "2027-01-05T00:00:00.000Z" }]);
    let quota = json!({ "pools": [{ "poolId": "plan", "state": "available", "meters": meters }] });
    let usage = json!({ "inputTokens": 5, "cachedReadTokens": 40, "cachedWriteTokens": 10, "outputTokens": 7 });
    let script = json!({ "prompts": { "Count": [
        { "update": { "sessionUpdate": "usage_update", "used": 21300, "size": 200000 } },
        { "end": { "stopReason": "end_turn", "usage": usage } },
        { "notify": { "method": "quota/status_update", "params": quota } },
    ]}});
    let id = desk.start_chat(&script, "Count");
    desk.wait_until(|desk| {
        let params = json!({ "chat_id": id });
        let usage = desk.client.result("usage.get", params);
        !usage["quota"].as_array().unwrap().is_empty()
    });
    let usage = desk.client.result("usage.get", json!({ "chat_id": id }));
    let mut meter = usage["quota"][0].clone();
    assert!(meter["seen_at"].is_i64());
    meter["seen_at"] = Value::Null;
    let expected = json!({
        "agent": "claude", "pool": "plan", "meter": "week", "label": "Weekly limit", "window": "P7D",
        "used_percent": 64.0, "resets_at": 1_799_107_200_000_i64, "state": "available", "seen_at": null,
    });
    assert_eq!(meter, expected);
    let tokens = json!([{ "agent": "claude", "input": 15, "cached": 40, "output": 7 }]);
    assert_eq!(
        usage["chat"],
        json!({ "context_used": 21300, "context_size": 200000, "tokens": tokens })
    );
    // News of the plan is not the agent starting to work by itself.
    assert_eq!(desk.statuses(&id), ["ended"]);
    let unknown = desk.client.ask("usage.get", json!({ "chat_id": "none" }));
    assert_eq!(error_code(&unknown), "unknown_chat");
    desk.close();
}

const PROMPT_ID: &str = "3b1f8f0a-52c4-4a6e-9d0b-7c1e2f3a4b5d";

#[test]
fn a_prompt_sent_twice_with_one_id_is_taken_once() {
    let mut desk = Desk::open();
    let script = json!({ "prompts": {
        "First": ["wait_for_cancel", { "end": { "stopReason": "cancelled" } }],
        "Second": [says("Two."), ends()],
    }});
    let id = desk.start_chat(&script, "First");
    desk.wait_for_chat(&id, |chat| chat["turn_started_at"].is_i64());
    let second = json!({ "chat_id": id, "text": "Second", "prompt_id": PROMPT_ID });
    assert_eq!(desk.client.result("chat.prompt", second.clone()), json!({}));
    assert_eq!(desk.client.result("chat.prompt", second.clone()), json!({}));
    let waiting = desk.waiting(&id);
    assert_eq!(waiting.len(), 1);
    assert_eq!(waiting[0]["id"], PROMPT_ID);

    let turn_id = desk.rows(&id, "turn")[0]["id"].clone();
    let cancel = json!({ "chat_id": id, "turn_id": turn_id });
    desk.client.result("chat.cancel", cancel);
    desk.wait_for_state(&id, "idle");
    desk.client
        .result("chat.releaseQueue", json!({ "chat_id": id }));
    desk.wait_for_state(&id, "idle");
    // It has left the queue, and is known as a turn now.
    assert_eq!(desk.client.result("chat.prompt", second), json!({}));
    assert_eq!(desk.waiting(&id), Vec::<Value>::new());
    assert_eq!(desk.statuses(&id), ["cancelled", "ended"]);
    assert_eq!(desk.rows(&id, "turn")[1]["id"], PROMPT_ID);

    let other = desk.start_chat(&script, "Second");
    for (chat_id, prompt_id) in [(&other, PROMPT_ID), (&id, "not a UUID")] {
        let params = json!({ "chat_id": chat_id, "text": "Second", "prompt_id": prompt_id });
        let refused = desk.client.ask("chat.prompt", params);
        assert_eq!(error_code(&refused), "bad_params");
    }
    desk.wait_for_state(&other, "idle");
    desk.close();
}

#[test]
fn a_start_sent_twice_with_one_id_makes_one_chat() {
    let mut desk = Desk::open();
    let script = json!({ "prompts": { "Hello": [says("Hello."), ends()] } });
    let folder = desk.folder("work", &script);
    let start =
        json!({ "folder": folder, "agent": "claude", "text": "Hello", "prompt_id": PROMPT_ID });
    let [first, second] = desk.client.results_of_two("chat.start", start.clone());
    assert_eq!(first, second);
    let id = first["chat_id"].as_str().unwrap().to_string();

    desk.wait_for_state(&id, "idle");
    assert_eq!(desk.client.result("chat.start", start), first);
    assert_eq!(desk.listed("chat").len(), 1);
    assert_eq!(desk.messages(&id), ["user: Hello", "agent: Hello."]);
    desk.close();
}
