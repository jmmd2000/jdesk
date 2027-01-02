//! Makes the rows of a chat again from its trace.

// The lint allows `unwrap` in tests, but it can't tell that the helper functions here are test code.
#![allow(clippy::unwrap_used)]

#[path = "common/agent.rs"]
mod agent;
#[path = "common/browser.rs"]
mod browser;
mod common;

use std::fs;
use std::process::Output;

use agent::{Desk, edits, ends, says};
use rusqlite::Connection;
use rusqlite::types::Value as SQLValue;
use serde_json::{Value, json};

const TABLES: [&str; 14] = [
    "chat",
    "segment",
    "turn",
    "message",
    "tool_call",
    "subagent",
    "approval",
    "question",
    "usage",
    "summary",
    "queued_prompt",
    "quota",
    "account",
    "folder_trust",
];

/// Every row, as `column=value`. The number of the last change is left out, and so is a chat's generation.
fn snapshot(database: &Connection) -> Vec<String> {
    let mut rows = Vec::new();
    for table in TABLES {
        let mut statement = database
            .prepare(&format!("SELECT * FROM {table} ORDER BY 1, 2"))
            .unwrap();
        let names: Vec<String> = statement.column_names().map(str::to_string).collect();
        let mut found = statement.query([]).unwrap();
        while let Some(row) = found.next().unwrap() {
            let mut fields = vec![table.to_string()];
            for (index, name) in names.iter().enumerate() {
                if name != "change" && name != "generation" {
                    let value: SQLValue = row.get(index).unwrap();
                    fields.push(format!("{name}={value:?}"));
                }
            }
            rows.push(fields.join(" "));
        }
    }
    rows
}

fn rebuild(desk: &Desk, id: &str) -> Output {
    let mut command = common::command(&desk.helper.data());
    command.args(["rebuild", id]).output().unwrap()
}

fn assert_done(output: &Output) {
    let error = String::from_utf8_lossy(&output.stderr);
    assert!(output.status.success(), "{error}");
}

/// A chat with a row of every kind, a cancel, a sleep and a session that is gone.
fn full_script() -> Value {
    let subagent = |state: &str| {
        json!({ "update": {
            "sessionUpdate": "subagent_update", "sessionId": "child", "title": "Count", "state": { "state": state },
        }})
    };
    let approval = json!({ "ask": { "method": "session/request_permission", "params": {
        "toolCall": { "toolCallId": "t-1", "title": "Edit list.txt", "kind": "edit" },
        "options": [{ "optionId": "yes", "name": "Yes", "kind": "allow_once" }],
    }}});
    let question = json!({ "ask": { "method": "elicitation/create", "params": {
        "message": "Which one?", "requestedSchema": { "type": "object", "properties": { "pick": { "type": "string" } } },
    }}});
    let account = json!({ "notify": { "method": "auth/status_update", "params": {
        "state": "authenticated", "accounts": [{ "label": "Made-up Plan", "active": true }],
    }}});
    let mut work = vec![says("I will edit it.")];
    work.extend(edits(
        "t-1",
        "/work/list.txt",
        Value::Null,
        "one\n",
        "completed",
    ));
    work.extend([
        approval,
        question,
        subagent("running"),
        subagent("idle"),
        account,
    ]);
    let title = json!({ "update": { "sessionUpdate": "session_info_update", "title": "Lists" } });
    let figures = json!({ "update": { "sessionUpdate": "usage_update", "used": 40, "size": 200 } });
    // Text over 4 KB goes to a file.
    let long = json!({ "update": {
        "sessionUpdate": "tool_call", "toolCallId": "t-2", "title": "Print", "status": "completed",
        "rawOutput": "x".repeat(5000),
    }});
    work.extend([title, figures, long, says("Done.")]);
    work.push(json!({ "end": { "stopReason": "end_turn", "usage": { "inputTokens": 5, "outputTokens": 7 } } }));
    json!({ "forgets_sessions": true, "prompts": {
        "Work": work,
        "Wait": [says("Waiting."), "wait_for_cancel", { "end": { "stopReason": "cancelled" } }],
        "Again": [says("Again."), ends()],
    }})
}

fn answer_requests(desk: &mut Desk, id: &str) {
    desk.wait_for_state(id, "approval");
    let approval = desk.rows(id, "approval")[0]["id"].clone();
    let params = json!({ "id": approval, "option_id": "yes" });
    desk.client.result("approval.answer", params);
    desk.wait_for_state(id, "question");
    let question = desk.rows(id, "question")[0]["id"].clone();
    let answer = json!({ "action": "accept", "content": { "pick": "a" } });
    let params = json!({ "id": question, "answer": answer });
    desk.client.result("question.answer", params);
}

#[test]
fn a_rebuilt_chat_has_the_rows_that_the_live_one_made() {
    let mut desk = Desk::open_with(vec![("JDESK_IDLE_MINUTES", "0.033".to_string())]);
    let id = desk.start_chat(&full_script(), "Work");
    answer_requests(&mut desk, &id);
    desk.wait_until(|desk| desk.statuses(&id) == ["ended"]);
    let wait = json!({ "chat_id": id, "text": "Wait" });
    desk.client.result("chat.prompt", wait);
    desk.wait_until(|desk| desk.messages(&id).last().unwrap() == "agent: Waiting.");
    let again = json!({ "chat_id": id, "text": "Again" });
    desk.client.result("chat.prompt", again);
    let turn_id = desk.rows(&id, "turn")[1]["id"].clone();
    let cancel = json!({ "chat_id": id, "turn_id": turn_id });
    desk.client.result("chat.cancel", cancel);
    desk.wait_until(|desk| desk.scopes().is_empty());
    // The held prompt wakes the chat, whose session is gone by then.
    desk.client
        .result("chat.releaseQueue", json!({ "chat_id": id }));
    desk.wait_until(|desk| desk.statuses(&id) == ["ended", "cancelled", "ended"]);
    desk.wait_for_state(&id, "idle");
    let summary =
        json!({ "chat_id": id, "agent": "claude", "raw": "## Done", "parts": 1, "written_at": 1 });
    desk.helper
        .write(&[json!({ "table": "summary", "id": "summary", "fields": summary })]);
    desk.wait_until(|desk| desk.scopes().is_empty());
    desk.wait_for_kept_place(&id);

    let own = json!({ "table": "chat", "id": id, "fields": { "title_by_user": "My lists" } });
    desk.helper.write(&[own]);
    let database = desk.database();
    let live = snapshot(&database);
    for table in TABLES {
        let is_empty = !live.iter().any(|row| row.starts_with(&format!("{table} ")));
        let may_be = ["queued_prompt", "quota", "folder_trust"].contains(&table);
        assert_eq!(is_empty, may_be, "{table}");
    }

    // What a wrong translation could have left.
    database
        .execute_batch(
            "DELETE FROM usage; DELETE FROM approval; DELETE FROM tool_call WHERE agent_tool_id = 't-1';
             UPDATE message SET text = 'wrong' WHERE role = 'agent'; UPDATE turn SET status = 'failed';
             UPDATE chat SET title = 'wrong'",
        )
        .unwrap();
    let generation = desk.chat(&id)["generation"].as_i64().unwrap();
    assert_done(&rebuild(&desk, &id));

    let rebuilt = snapshot(&database);
    for (live, rebuilt) in live.iter().zip(&rebuilt) {
        assert_eq!(live, rebuilt);
    }
    assert_eq!(live.len(), rebuilt.len());
    let found = desk
        .client
        .result("search.find", json!({ "text": "Waiting" }));
    assert_eq!(found["results"][0]["count"], 1);
    assert_eq!(desk.chat(&id)["generation"], generation + 1);
    let copies = fs::read_dir(desk.helper.data().join("backups/before-change")).unwrap();
    assert_eq!(copies.count(), 1);
    assert_eq!(
        fs::read_dir(desk.helper.data().join("spool"))
            .unwrap()
            .count(),
        0
    );

    // The chat goes on from there.
    desk.client
        .result("chat.prompt", json!({ "chat_id": id, "text": "Again" }));
    desk.wait_until(|desk| desk.statuses(&id).len() == 4 && desk.statuses(&id)[3] == "ended");
    desk.close();
}

/// A turn that asks a question with no request, in the way of Antigravity.
fn asking_script() -> Value {
    let args =
        json!({ "questions": [{ "question": "Which bed?", "options": ["North", "South"] }] });
    let asks = json!({ "update": {
        "sessionUpdate": "tool_call", "toolCallId": "ask", "name": "ask_question", "args": args,
        "title": "Run ask_question", "kind": "other", "status": "pending",
    }});
    json!({ "prompts": {
        "Ask": [says("I need to know."), asks, says("Which bed?"), ends()],
        "Which bed? South": [says("South."), ends()],
        "Dig": [says("Dug."), ends()],
    }})
}

/// The user closes one question while the chat sleeps, which the trace knows nothing of.
#[test]
fn a_rebuilt_chat_has_its_questions_with_what_became_of_each() {
    let mut desk = Desk::open_with(vec![("JDESK_IDLE_MINUTES", "0.02".to_string())]);
    let id = desk.start_chat_with("antigravity", &asking_script(), "Ask");
    let ends_turn = |desk: &mut Desk, count: usize| {
        desk.wait_until(|desk| desk.statuses(&id) == vec!["ended"; count]);
    };
    let ask = |desk: &mut Desk, text: &str| {
        let params = json!({ "chat_id": id, "text": text });
        desk.client.result("chat.prompt", params);
    };
    let answer = |desk: &mut Desk, answer: Value| {
        let question = desk.rows(&id, "question").pop().unwrap()["id"].clone();
        let params = json!({ "id": question, "answer": answer });
        desk.client.result("question.answer", params);
    };
    ends_turn(&mut desk, 1);
    desk.wait_until(|desk| desk.scopes().is_empty());
    answer(&mut desk, json!({ "action": "decline" }));
    ask(&mut desk, "Ask");
    ends_turn(&mut desk, 2);
    ask(&mut desk, "Dig");
    ends_turn(&mut desk, 3);
    ask(&mut desk, "Ask");
    ends_turn(&mut desk, 4);
    desk.wait_until(|desk| desk.scopes().is_empty());
    let south = json!({ "action": "accept", "content": { "question_0": "South" } });
    answer(&mut desk, south);
    ends_turn(&mut desk, 5);
    ask(&mut desk, "Ask");
    ends_turn(&mut desk, 6);
    desk.wait_until(|desk| desk.scopes().is_empty());
    desk.wait_for_kept_place(&id);

    let live = snapshot(&desk.database());
    let questions = live.iter().filter(|row| row.starts_with("question "));
    assert_eq!(questions.count(), 4);
    assert_done(&rebuild(&desk, &id));
    let rebuilt = snapshot(&desk.database());
    for (live, rebuilt) in live.iter().zip(&rebuilt) {
        assert_eq!(live, rebuilt);
    }
    assert_eq!(live.len(), rebuilt.len());
    assert_eq!(desk.chat(&id)["state"], "question");
    desk.close();
}

#[test]
fn a_chat_that_works_or_has_lost_lines_is_not_rebuilt() {
    let mut desk = Desk::open();
    let script = json!({ "prompts": {
        "Wait": [says("Waiting."), "wait_for_cancel", ends()],
        "Hello": [says("Hello."), ends()],
    }});
    let works = desk.start_chat(&script, "Wait");
    desk.wait_until(|desk| {
        desk.messages(&works)
            .last()
            .is_some_and(|text| text == "agent: Waiting.")
    });
    let refused = rebuild(&desk, &works);
    assert!(String::from_utf8_lossy(&refused.stderr).contains("work to do"));

    let id = desk.start_chat(&script, "Hello");
    desk.wait_for_state(&id, "idle");
    desk.wait_until(|desk| desk.statuses(&id) == ["ended"]);
    // An idle chat goes to sleep for it.
    assert_done(&rebuild(&desk, &id));
    assert_eq!(desk.scopes().len(), 1);

    let trace = desk.helper.data().join("trace").join(&id);
    let file = fs::read_dir(&trace).unwrap().next().unwrap().unwrap();
    fs::remove_file(file.path()).unwrap();
    let before = snapshot(&desk.database());
    let refused = rebuild(&desk, &id);
    assert!(String::from_utf8_lossy(&refused.stderr).contains("not whole"));
    assert_eq!(snapshot(&desk.database()), before);
    let unknown = rebuild(&desk, "none");
    assert!(String::from_utf8_lossy(&unknown.stderr).contains("no such chat"));
    desk.close();
}
