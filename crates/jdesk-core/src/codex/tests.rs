use std::path::Path;

use proptest::prelude::*;
use serde_json::json;

use super::*;
use crate::change::Answer;
use crate::chat::{Event, Phase};
use crate::record::Table;
use crate::testing::{Thread, raw, update_line};

const MAIN: &str = "main-thread";
const CHILD: &str = "main-thread:subagent:child-thread";

fn agent() -> CodexAgent {
    CodexAgent::new(command(Path::new("/opt/adapters"), Path::new("/opt/codex")))
}

// Lines

fn command_starts(id: &str) -> Value {
    json!({
        "sessionUpdate": "tool_call",
        "toolCallId": id,
        "name": "exec_command",
        "kind": "execute",
        "title": "sort plants.txt",
        "status": "in_progress",
        "content": [{ "type": "terminal", "terminalId": id }],
        "rawInput": { "command": "sort plants.txt", "cwd": "/work" },
        "_meta": { "terminal_info": { "cwd": "/work", "terminal_id": id } },
    })
}

fn command_prints(id: &str, text: &str) -> Value {
    json!({
        "sessionUpdate": "tool_call_update",
        "toolCallId": id,
        "_meta": { "terminal_output_delta": { "data": text, "terminal_id": id } },
    })
}

fn command_ends(id: &str) -> Value {
    json!({
        "sessionUpdate": "tool_call_update",
        "toolCallId": id,
        "name": "exec_command",
        "status": "completed",
        "rawOutput": { "exit_code": 0 },
        "_meta": { "terminal_exit": { "exit_code": 0, "signal": null, "terminal_id": id } },
    })
}

fn edit_starts(id: &str) -> Value {
    json!({
        "sessionUpdate": "tool_call",
        "toolCallId": id,
        "kind": "edit",
        "title": "Editing files",
        "status": "in_progress",
        "content": [{ "type": "diff", "path": "/work/list.txt", "oldText": null, "newText": "one\n", "_meta": { "kind": "add" } }],
        "locations": [{ "path": "/work/list.txt" }],
    })
}

fn asks_to_edit(id: &str) -> Value {
    json!({
        "id": 0,
        "method": "session/request_permission",
        "params": {
            "sessionId": MAIN,
            "toolCall": { "toolCallId": id, "title": "Edit files", "kind": "edit", "status": "pending" },
            "options": [
                { "optionId": "allow_once", "name": "Yes, proceed", "kind": "allow_once" },
                { "optionId": "cancel", "name": "No", "kind": "reject_once" },
            ],
        },
    })
}

fn prompt_ends(stop_reason: &str) -> Value {
    json!({ "id": "p-1", "result": { "stopReason": stop_reason } })
}

// Turns and tool calls

#[test]
fn what_a_command_prints_is_its_output() {
    let mut thread = Thread::prompted(agent());
    thread.update(MAIN, command_starts("exec-1"));
    thread.update(MAIN, command_prints("exec-1", "fern\n"));
    let output = |thread: &Thread| thread.rows(Table::ToolCall)[0].fields["output"].clone();
    assert_eq!(output(&thread), "fern\n");

    // A long text is not written again with each piece.
    let long = "moss\n".repeat(1000);
    thread.update(MAIN, command_prints("exec-1", &long));
    thread.update(MAIN, command_prints("exec-1", "reed\n"));
    assert_eq!(output(&thread), "fern\n");
    thread.update(MAIN, command_ends("exec-1"));
    assert_eq!(output(&thread), format!("fern\n{long}reed\n"));
    let extra = &thread.rows(Table::ToolCall)[0].fields["extra"];
    assert_eq!(extra["rawOutput"], json!({ "exit_code": 0 }));
    assert_eq!(extra["_meta"]["terminal_exit"]["exit_code"], 0);
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(64))]

    #[test]
    fn no_piece_of_the_output_is_lost(pieces in proptest::collection::vec("[a-zé\\n]{0,2000}", 1..8)) {
        let mut thread = Thread::prompted(agent());
        thread.update(MAIN, command_starts("exec-1"));
        for piece in &pieces {
            thread.update(MAIN, command_prints("exec-1", piece));
        }
        thread.update(MAIN, command_ends("exec-1"));
        let output = &thread.rows(Table::ToolCall)[0].fields["output"];
        prop_assert_eq!(output, &json!(pieces.concat()));
    }
}

#[test]
fn output_that_comes_whole_replaces_the_pieces() {
    let mut thread = Thread::prompted(agent());
    thread.update(MAIN, command_starts("exec-1"));
    thread.update(MAIN, command_prints("exec-1", "fe"));
    let mut end = command_ends("exec-1");
    end["content"] =
        json!([{ "type": "content", "content": { "type": "text", "text": "fern\nmoss\n" } }]);
    thread.update(MAIN, end);
    assert_eq!(
        thread.rows(Table::ToolCall)[0].fields["output"],
        "fern\nmoss\n"
    );
}

#[test]
fn a_refused_call_ends_with_its_turn() {
    let mut thread = Thread::prompted(agent());
    thread.update(MAIN, command_starts("exec-1"));
    thread.update(MAIN, edit_starts("exec-2"));
    thread.hear(&asks_to_edit("exec-2"));
    let row_id = thread.rows(Table::Approval)[0].id.clone();
    let answer = Answer::Chosen {
        option_id: "cancel".to_string(),
    };
    thread.take(Event::RequestAnswered { row_id, answer });
    thread.hear(&prompt_ends("cancelled"));

    assert_eq!(thread.state.phase, Phase::Idle);
    let turn = &thread.rows(Table::Turn)[0].fields;
    assert_eq!(turn["status"], "ended");
    assert_eq!(turn["stop_reason"], "cancelled");
    let calls = thread.rows(Table::ToolCall);
    assert_eq!(calls[1].fields["status"], "cancelled");
    assert_ne!(calls[1].fields["ended_at"], Value::Null);
    // The other command was not refused, and may still run.
    assert_eq!(calls[0].fields["status"], "in_progress");
}

#[test]
fn an_allowed_call_keeps_its_own_end() {
    let mut thread = Thread::prompted(agent());
    thread.update(MAIN, edit_starts("exec-1"));
    thread.hear(&asks_to_edit("exec-1"));
    thread.update(
        MAIN,
        json!({ "sessionUpdate": "tool_call_update", "toolCallId": "exec-1", "status": "completed" }),
    );
    thread.hear(&prompt_ends("cancelled"));
    assert_eq!(
        thread.rows(Table::ToolCall)[0].fields["status"],
        "completed"
    );
}

#[test]
fn a_background_command_ends_in_its_old_row_and_opens_no_turn() {
    let mut thread = Thread::prompted(agent());
    thread.update(MAIN, command_starts("exec-1"));
    thread.hear(&prompt_ends("end_turn"));
    assert_eq!(
        thread.rows(Table::ToolCall)[0].fields["status"],
        "in_progress"
    );

    thread.update(MAIN, command_ends("exec-1"));
    assert_eq!(thread.state.phase, Phase::Idle);
    assert_eq!(thread.rows(Table::Turn).len(), 1);
    let calls = thread.rows(Table::ToolCall);
    assert_eq!(calls.len(), 1);
    assert_eq!(calls[0].fields["status"], "completed");
}

// Subagents

#[test]
fn a_subagent_has_its_prompt_its_work_and_its_answer() {
    let mut thread = Thread::prompted(agent());
    let news = |fields: Value| {
        let mut update = json!({ "sessionUpdate": "subagent_update", "sessionId": CHILD });
        for (name, value) in fields.as_object().unwrap() {
            update[name] = value.clone();
        }
        update
    };
    let task = |id: &str| {
        json!({
            "sessionUpdate": "session_message",
            "messageId": id,
            "senderSessionId": MAIN,
            "recipientSessionId": CHILD,
            "content": [{ "type": "text", "text": "Count them." }],
        })
    };
    thread.update(MAIN, news(json!({ "capabilities": {} })));
    thread.update(MAIN, task("exec-0:to:child"));
    thread.update(MAIN, news(json!({ "state": { "state": "running" } })));
    thread.update(CHILD, task("m-2"));
    // Codex joins the two copies once both have been sent.
    let link = json!({ "sessionUpdate": "session_message", "messageId": "exec-0:to:child", "recipientMessageId": "m-2" });
    thread.update(MAIN, link);
    thread.update(CHILD, command_starts("exec-1"));
    thread.update(CHILD, command_prints("exec-1", "12\n"));
    thread.update(CHILD, command_ends("exec-1"));
    thread.update(
        CHILD,
        json!({
            "sessionUpdate": "agent_message_chunk",
            "messageId": "m-3",
            "content": { "type": "text", "text": "There are 12." },
        }),
    );
    let idle = json!({ "state": { "state": "idle", "stopReason": "end_turn" } });
    thread.update(MAIN, news(idle));

    let subagents = thread.rows(Table::Subagent);
    assert_eq!(subagents.len(), 1);
    assert_eq!(subagents[0].fields["state"], "idle");
    assert_eq!(subagents[0].fields["agent_tool_id"], "exec-0");
    let subagent_id = json!(subagents[0].id);
    let call = &thread.rows(Table::ToolCall)[0].fields;
    assert_eq!(call["subagent_id"], subagent_id);
    assert_eq!(call["output"], "12\n");
    let messages: Vec<_> = thread
        .rows(Table::Message)
        .into_iter()
        .filter(|row| row.fields["subagent_id"] == subagent_id)
        .map(|row| row.text.as_str())
        .collect();
    assert_eq!(messages, ["Count them.", "There are 12."]);
    let turn = &thread.rows(Table::Turn)[0].fields;
    assert!(!turn.contains_key("extra"), "{turn:?}");
}

// What Codex offers

#[test]
fn the_command_carries_the_settings_of_the_adapter() {
    let command = agent().command();
    assert_eq!(command.program, "node");
    let config: Value = serde_json::from_str(&command.environment["CODEX_CONFIG"]).unwrap();
    let names = json!(["CLAUDE.md"]);
    assert_eq!(config["project_doc_fallback_filenames"], names);
    assert_eq!(config["features"]["default_mode_request_user_input"], true);
}

#[test]
fn signs_in_with_the_method_that_opens_no_browser() {
    let before = json!({ "state": "unknown" });
    assert_eq!(agent().sign_in(Some(&before)), SignIn::Unknown);
    let call = agent().sign_in_call().unwrap();
    assert_eq!(call.method_id, "chat-gpt-device-code");
}

#[test]
fn a_session_in_use_elsewhere_is_not_gone() {
    let in_use = json!({
        "code": -32600,
        "message": "This Codex session is in use by another Codex client.",
        "data": { "reason": "thread_active_writer" },
    });
    assert!(!agent().session_is_gone(&in_use));
    let gone = json!({ "code": -32002, "message": "Session not found: made-up" });
    assert!(agent().session_is_gone(&gone));
}

#[test]
fn a_new_process_forgets_the_commands_of_the_last_one() {
    let agent = agent();
    let mut sent = SentRequests::default();
    let piece = |text: &str| raw(&update_line(MAIN, command_prints("exec-1", text)));
    let output = |translated: Translated| match translated {
        Translated::Update(changes) => match changes.as_slice() {
            [crate::change::Change::ToolCall(call)] => call.output.clone(),
            other => panic!("not one tool call: {other:?}"),
        },
        other => panic!("not an update: {other:?}"),
    };
    agent.translate(&piece("fern "), &sent);
    let joined = output(agent.translate(&piece("moss"), &sent));
    assert_eq!(joined.as_deref(), Some("fern moss"));

    sent.note_sent(r#"{"id":1,"method":"initialize"}"#);
    agent.translate(&raw(&json!({ "id": 1, "result": {} })), &sent);
    let fresh = output(agent.translate(&piece("moss"), &sent));
    assert_eq!(fresh.as_deref(), Some("moss"));
}

/// Whatever is named here is sent without the user asking for it.
#[test]
fn codex_names_no_command_that_tells_of_its_plan() {
    assert_eq!(agent().quota_command(), None);
}

// Plan mode

/// The options of a session, with what is chosen for planning and for the permission mode.
fn options(planning: &str, mode: &str) -> Value {
    let choices = |values: &[&str]| {
        values
            .iter()
            .map(|value| json!({ "value": value }))
            .collect::<Vec<_>>()
    };
    json!({ "sessionUpdate": "config_option_update", "configOptions": [
        { "id": "mode", "category": "mode", "currentValue": mode, "options": choices(&["read-only", "agent"]) },
        { "id": "collaboration_mode", "category": "collaboration_mode", "currentValue": planning,
          "options": choices(&["default", "plan"]) },
    ] })
}

#[test]
fn planning_is_a_mode_until_the_session_stops_planning() {
    let mut thread = Thread::prompted(agent());
    let mode = |thread: &Thread| thread.rows(Table::Chat)[0].fields["mode"].clone();
    let changes_to =
        |mode: &str| json!({ "sessionUpdate": "current_mode_update", "currentModeId": mode });

    thread.update(MAIN, options("default", "agent"));
    assert_eq!(mode(&thread), "agent");
    let modes = &thread.rows(Table::Segment)[0].fields["options"]["modes"];
    assert_eq!(modes[2]["value"], "plan");

    thread.update(MAIN, options("plan", "read-only"));
    assert_eq!(mode(&thread), "plan");
    thread.update(MAIN, changes_to("read-only"));
    assert_eq!(mode(&thread), "plan");

    thread.update(MAIN, options("default", "read-only"));
    assert_eq!(mode(&thread), "read-only");
    thread.update(MAIN, changes_to("agent"));
    assert_eq!(mode(&thread), "agent");
}

#[test]
fn planning_asks_first_and_any_other_mode_ends_it() {
    let agent = agent();
    let plan = agent.mode_setting("plan");
    assert_eq!(
        (plan.mode, plan.option),
        ("read-only", Some(("collaboration_mode", "plan")))
    );
    let auto = agent.mode_setting("agent");
    assert_eq!(
        (auto.mode, auto.option),
        ("agent", Some(("collaboration_mode", "default")))
    );
}
