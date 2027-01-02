use proptest::prelude::*;
use serde_json::json;

use super::*;
use crate::chat::Phase;
use crate::record::Table;
use crate::testing::{Row, Thread};

const MAIN: &str = "main-session";
const CHILD: &str = "aaaaaaaa-0000-4000-8000-000000000001";
const OTHER_CHILD: &str = "aaaaaaaa-0000-4000-8000-000000000002";

fn agent() -> AntigravityAgent {
    AntigravityAgent::new(command(Path::new("/opt/agy")))
}

// Lines

/// A line of a command's call. Each one repeats the whole call.
fn runs_command(kind: &str, id: &str, status: &str) -> Value {
    json!({
        "sessionUpdate": kind,
        "toolCallId": id,
        "name": "run_command",
        "args": { "CommandLine": "ls /work" },
        "status": status,
        "kind": "execute",
        "title": "ls /work",
        "rawInput": { "CommandLine": "ls /work" },
    })
}

fn launch(id: &str, role: &str) -> [Value; 2] {
    let input = json!({ "Model": "flash", "Prompt": "Count the plants.", "Role": role, "TypeName": "research" });
    ["tool_call", "tool_call_update"].map(|kind| {
        let has_started = kind == "tool_call_update";
        json!({
            "sessionUpdate": kind,
            "toolCallId": id,
            "name": "invoke_subagent",
            "args": input,
            "status": if has_started { "completed" } else { "in_progress" },
            "kind": "other",
            "title": "Run invoke_subagent",
            "rawInput": input,
        })
    })
}

fn asks_to_run(id: &str) -> Value {
    json!({
        "id": "1",
        "method": "session/request_permission",
        "params": {
            "sessionId": MAIN,
            "toolCall": runs_command("tool_call", id, "pending"),
            "options": [
                { "optionId": "allow", "name": "Allow", "kind": "allow_once" },
                { "optionId": "deny", "name": "Deny", "kind": "reject_once" },
            ],
        },
    })
}

fn prompt_ends() -> Value {
    json!({ "id": "p-1", "result": { "stopReason": "end_turn" } })
}

// Subagents

#[test]
fn the_prefix_of_a_calls_id_gives_the_call_to_a_subagent() {
    let mut thread = Thread::prompted(agent());
    for line in launch("call_1", "Plant Counter") {
        thread.update(MAIN, line);
    }
    assert_eq!(thread.rows(Table::Subagent).len(), 1);

    let child_call = format!("{CHILD}:call_2");
    thread.update(MAIN, runs_command("tool_call", &child_call, "pending"));
    thread.hear(&asks_to_run(&child_call));
    thread.update(
        MAIN,
        runs_command("tool_call_update", &child_call, "completed"),
    );
    thread.update(MAIN, runs_command("tool_call", "call_3", "in_progress"));

    let subagents = thread.rows(Table::Subagent);
    assert_eq!(subagents.len(), 1);
    assert_eq!(subagents[0].fields["agent_session_id"], "call_1");
    assert_eq!(subagents[0].fields["title"], "Plant Counter");
    assert_eq!(subagents[0].fields["kind"], "research");
    assert_eq!(subagents[0].fields["agent_tool_id"], "call_1");
    assert_eq!(subagents[0].fields["state"], "running");
    let subagent_id = json!(subagents[0].id);
    let callers: Vec<_> = thread
        .rows(Table::ToolCall)
        .into_iter()
        .map(|row| (&row.fields["agent_tool_id"], &row.fields["subagent_id"]))
        .collect();
    assert_eq!(
        callers,
        [
            (&json!("call_1"), &Value::Null),
            (&json!(child_call), &subagent_id),
            (&json!("call_3"), &Value::Null),
        ]
    );
    let approval = &thread.rows(Table::Approval)[0].fields;
    assert_eq!(approval["subagent_id"], subagent_id);
    let call = thread.rows(Table::ToolCall)[1];
    assert_eq!(approval["tool_call_id"], json!(call.id));

    thread.hear(&prompt_ends());
    assert_eq!(thread.rows(Table::Subagent)[0].fields["state"], "idle");
}

#[test]
fn a_launch_gives_a_subagent_with_its_prompt_until_the_turn_ends() {
    let mut thread = Thread::prompted(agent());
    for (id, role) in [("call_1", "Plant Counter"), ("call_2", "Pot Counter")] {
        for line in launch(id, role) {
            thread.update(MAIN, line);
        }
    }
    let subagents = thread.rows(Table::Subagent);
    let titles: Vec<_> = subagents.iter().map(|row| &row.fields["title"]).collect();
    assert_eq!(titles, ["Plant Counter", "Pot Counter"]);
    assert_eq!(subagents[1].fields["extra"]["chosen"]["model"], "flash");
    assert_eq!(subagents[1].fields["state"], "running");
    let prompts: Vec<_> = thread
        .rows(Table::Message)
        .into_iter()
        .filter(|row| row.fields["subagent_id"] == json!(subagents[1].id))
        .collect();
    assert_eq!(prompts.len(), 1);
    assert_eq!(prompts[0].fields["role"], "user");

    thread.hear(&prompt_ends());
    for subagent in thread.rows(Table::Subagent) {
        assert_eq!(subagent.fields["state"], "idle");
    }
}

#[test]
fn a_launch_that_fails_ends_its_subagent() {
    let mut thread = Thread::prompted(agent());
    let [starts, mut ends] = launch("call_1", "Plant Counter");
    ends["status"] = json!("failed");
    thread.update(MAIN, starts);
    thread.update(MAIN, ends);
    let subagent = &thread.rows(Table::Subagent)[0].fields;
    assert_eq!(subagent["state"], "idle");
    assert_eq!(subagent["stop_reason"], "failed");
}

#[test]
fn the_words_of_a_call_tell_which_of_several_subagents_made_it() {
    let mut thread = Thread::prompted(agent());
    for (id, role) in [
        ("call_1", "Reader of beds.txt"),
        ("call_2", "Reader of pots.txt"),
    ] {
        for line in launch(id, role) {
            thread.update(MAIN, line);
        }
    }
    for (child, file) in [(CHILD, "pots.txt"), (OTHER_CHILD, "something.txt")] {
        let mut line = runs_command("tool_call", &format!("{child}:call_3"), "completed");
        line["rawInput"] = json!({ "CommandLine": format!("cat /work/{file}") });
        thread.update(MAIN, line);
    }
    assert_eq!(thread.rows(Table::Subagent).len(), 2);
    let titles: Vec<_> = thread.rows(Table::ToolCall)[2..]
        .iter()
        .map(|call| {
            let subagents = thread.rows(Table::Subagent);
            let caller = subagents
                .iter()
                .find(|row| json!(row.id) == call.fields["subagent_id"])
                .unwrap();
            caller.fields["title"].clone()
        })
        .collect();
    assert_eq!(titles, ["Reader of pots.txt", "Reader of beds.txt"]);
}

#[test]
fn a_call_that_may_be_of_several_subagents_is_given_to_none_of_them() {
    let mut thread = Thread::prompted(agent());
    for (id, role) in [("call_1", "Plant Counter"), ("call_2", "Pot Counter")] {
        for line in launch(id, role) {
            thread.update(MAIN, line);
        }
    }
    let id = format!("{CHILD}:call_3");
    thread.update(MAIN, runs_command("tool_call", &id, "completed"));
    let subagents = thread.rows(Table::Subagent);
    assert_eq!(subagents.len(), 3);
    assert_eq!(subagents[2].fields["agent_session_id"], CHILD);
    assert!(!subagents[2].fields.contains_key("title"));
}

#[test]
fn a_subagent_that_works_in_a_later_turn_runs_again() {
    let mut thread = Thread::prompted(agent());
    let call = |id: &str| format!("{CHILD}:{id}");
    thread.update(
        MAIN,
        runs_command("tool_call", &call("call_1"), "in_progress"),
    );
    thread.hear(&prompt_ends());
    let state = |thread: &Thread| thread.rows(Table::Subagent)[0].fields["state"].clone();

    // The end of an old call starts nothing.
    thread.update(
        MAIN,
        runs_command("tool_call_update", &call("call_1"), "completed"),
    );
    assert_eq!(state(&thread), "idle");
    assert_eq!(thread.state.phase, Phase::Idle);

    thread.update(
        MAIN,
        runs_command("tool_call", &call("call_2"), "in_progress"),
    );
    assert_eq!(state(&thread), "running");
    assert_eq!(thread.rows(Table::Subagent).len(), 1);
}

#[test]
fn another_kind_of_prefix_makes_no_subagent() {
    let mut thread = Thread::prompted(agent());
    for id in ["server:call_1", "a-b-c-d-e:call_2", ":call_3", "call_4:"] {
        thread.update(MAIN, runs_command("tool_call", id, "completed"));
    }
    assert!(thread.rows(Table::Subagent).is_empty());
    assert_eq!(thread.rows(Table::ToolCall).len(), 4);
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(64))]

    /// Whatever the order, each call has one row, and it belongs to whoever the ID names.
    #[test]
    fn every_call_reaches_its_caller(calls in proptest::collection::vec((0usize..3, any::<bool>()), 1..24)) {
        let mut thread = Thread::prompted(agent());
        for (index, (caller, ends)) in calls.iter().enumerate() {
            let prefix = ["", CHILD, OTHER_CHILD][*caller];
            let id = if prefix.is_empty() { format!("call_{index}") } else { format!("{prefix}:call_{index}") };
            thread.update(MAIN, runs_command("tool_call", &id, "in_progress"));
            if *ends {
                thread.update(MAIN, runs_command("tool_call_update", &id, "completed"));
            }
            let caller_of = |call: &Row| {
                let subagents = thread.rows(Table::Subagent);
                let subagent = subagents.iter().find(|row| json!(row.id) == call.fields["subagent_id"]);
                subagent.map_or(json!(""), |row| row.fields["agent_session_id"].clone())
            };
            let rows = thread.rows(Table::ToolCall);
            prop_assert_eq!(rows.len(), index + 1);
            prop_assert_eq!(caller_of(rows[index]), json!(prefix));
        }
    }
}

// Quota

#[test]
fn reads_the_plan_from_the_text_of_its_command() {
    let text = "### Session\n- Context: 0 / 1048576 tokens (0%)\n- Total tokens: 0\n\n### Quota\n\
        - **Gemini Models**\n  - Weekly Limit Remaining: 97% (resets 2030-01-07 00:42 GMT)\n\
        - **Other Models**\n  - Daily Limit Remaining: 12.5%\n  - Weekly Limit Remaining: 0% (resets 07.01.2030 9:00 GMT)";
    let meters = agent().quota_from_text(text).unwrap();
    let week = MeterNews {
        pool: "Gemini Models".to_string(),
        meter: "Weekly Limit".to_string(),
        label: "Weekly Limit".to_string(),
        window: Some("P7D".to_string()),
        used_percent: Some(3.0),
        resets_at: Some(1_893_976_920_000),
        state: None,
    };
    let other_day = MeterNews {
        pool: "Other Models".to_string(),
        meter: "Daily Limit".to_string(),
        label: "Daily Limit".to_string(),
        window: None,
        used_percent: Some(87.5),
        resets_at: None,
        state: None,
    };
    let other_week = MeterNews {
        pool: "Other Models".to_string(),
        used_percent: Some(100.0),
        resets_at: None,
        ..week.clone()
    };
    assert_eq!(meters, [week, other_day, other_week]);
}

#[test]
fn each_limit_that_has_a_length_gets_it() {
    let text = "### Quota\n- **Gemini Models**\n  - Weekly Limit Remaining: 97%\n  - Five Hour Limit Remaining: 84%";
    let meters = agent().quota_from_text(text).unwrap();
    let windows: Vec<_> = meters.iter().map(|meter| meter.window.as_deref()).collect();
    assert_eq!(windows, [Some("P7D"), Some("PT5H")]);
}

#[test]
fn text_with_no_limit_does_not_count_as_an_empty_plan() {
    for text in [
        "",
        "Sign in to see your plan.",
        "### Session\n- **Models**\n  - Weekly Limit Remaining: 97%",
        "### Quota\n- **Gemini Models**\n  - Weekly Limit Remaining: most of it",
        "### Quota\n- **Gemini Models**\n  - Weekly Limit Remaining: 970%",
        "### Quota\n  - Weekly Limit Remaining: 97%",
    ] {
        assert_eq!(agent().quota_from_text(text), None, "{text}");
    }
}

// Questions

/// A call that asks. The agent says nothing of its end.
fn asks(id: &str, args: &Value) -> Value {
    json!({
        "sessionUpdate": "tool_call",
        "toolCallId": id,
        "name": "ask_question",
        "args": args,
        "status": "pending",
        "kind": "other",
        "title": "Run ask_question",
        "rawInput": args,
    })
}

#[test]
fn a_call_that_asks_becomes_a_question_and_no_tool_call() {
    let mut thread = Thread::prompted(agent());
    let args = json!({ "questions": [{
        "question": "Which bed comes first?",
        "options": ["North", "(Recommended) South", "South"],
        "is_multi_select": false,
    }]});
    thread.update(MAIN, asks("call_1", &args));
    let mut again = asks("call_1", &args);
    again["sessionUpdate"] = json!("tool_call_update");
    thread.update(MAIN, again);
    assert!(thread.rows(Table::ToolCall).is_empty());
    let [question] = thread.rows(Table::Question)[..] else {
        panic!("not one question");
    };
    assert_eq!(question.fields["message"], "Which bed comes first?");
    assert!(!question.fields.contains_key("request_id"));
    let form = json!({ "type": "object", "properties": {
        "question_0": { "type": "string", "title": "Answer", "oneOf": [
            { "const": "North", "title": "North" },
            { "const": "South", "title": "(Recommended) South" },
        ]},
        "question_0_custom": { "type": "string", "title": "Other" },
    }});
    assert_eq!(question.fields["options"], form);

    thread.hear(&prompt_ends());
    assert_eq!(thread.state.phase, Phase::Idle);
    assert_eq!(thread.state.standing_questions.len(), 1);
}

#[test]
fn several_questions_make_one_form() {
    let mut thread = Thread::prompted(agent());
    let args = json!({ "questions": [
        { "question": "Which tools?", "options": ["Rake", "Hoe"], "is_multi_select": true },
        { "question": "When?" },
    ]});
    thread.update(MAIN, asks("call_1", &args));
    let question = &thread.rows(Table::Question)[0].fields;
    assert_eq!(question["message"], "2 questions");
    let choice = |value: &str| json!({ "const": value, "title": value });
    let form = json!({ "type": "object", "properties": {
        "question_0": {
            "type": "array",
            "title": "Which tools?",
            "items": { "anyOf": [choice("Rake"), choice("Hoe")] },
        },
        "question_0_custom": { "type": "string", "title": "Other" },
        "question_1": { "type": "string", "title": "When?" },
    }});
    assert_eq!(question["options"], form);
}

#[test]
fn a_call_with_arguments_that_can_not_be_read_stays_a_tool_call() {
    for args in [
        json!(null),
        json!({}),
        json!({ "questions": [] }),
        json!({ "questions": "Which bed?" }),
        json!({ "questions": [{ "question": " " }] }),
        json!({ "questions": [{ "question": "Which bed?", "options": [{ "name": "North" }] }] }),
    ] {
        let mut thread = Thread::prompted(agent());
        thread.update(MAIN, asks("call_1", &args));
        assert!(thread.rows(Table::Question).is_empty(), "{args}");
        assert_eq!(thread.rows(Table::ToolCall).len(), 1);
        thread.hear(&prompt_ends());
        assert!(!thread.state.is_working());
    }
}

// What Antigravity offers

#[test]
fn a_list_of_modes_from_an_older_version_is_completed() {
    let mode = |value: &str| OptionChoice {
        value: value.to_string(),
        name: value.to_string(),
    };
    let mut modes = vec![mode("default")];
    agent().complete_modes(&mut modes);
    let values: Vec<_> = modes.iter().map(|mode| mode.value.as_str()).collect();
    assert_eq!(values, ["default", "accept-edits", "auto", "plan"]);
    assert!(values.iter().all(|value| agent().offers_mode(value)));
    assert!(!agent().offers_mode("made-up"));

    let mut none = Vec::new();
    agent().complete_modes(&mut none);
    assert_eq!(none, []);
}

#[test]
fn any_failed_resume_counts_as_a_session_that_is_gone() {
    let error = json!({ "code": -32603, "message": "Failed to read session made-up" });
    assert!(agent().session_is_gone(&error));
}

#[test]
fn takes_added_instructions_in_its_own_meta() {
    let mut params = json!({ "cwd": "/pond" });
    agent().add_instructions(&mut params, "Hello");
    let meta = json!({ "antigravity": { "systemPrompt": { "append": "Hello" } } });
    assert_eq!(params, json!({ "cwd": "/pond", "_meta": meta }));
}
