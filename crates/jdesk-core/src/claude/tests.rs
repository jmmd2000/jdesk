use std::path::Path;
use std::time::Duration;

use proptest::prelude::*;
use serde_json::Map;

use super::*;
use crate::agent::read_line;
use crate::change::{Answer, RecordWrite, RequestKind};
use crate::chat::{
    ChatState, Clocks, Effect, Event, Limits, Phase, StartOptions, SteadyTime, WallTime, step,
};
use crate::line::LinePlace;
use crate::record::Table;
use crate::recorder::{NextPositions, Recorder};

const MAIN: &str = "main-session";
const CHILD: &str = "child-session";
const LAUNCH: &str = "toolu_launch";

/// A chat that hears lines from Claude, and the rows they make.
struct Thread {
    agent: ClaudeAgent,
    sent: SentRequests,
    state: ChatState,
    recorder: Recorder,
    line: i64,
    rows: Vec<Row>,
}

struct Row {
    table: Table,
    id: String,
    fields: Map<String, Value>,
    text: String,
}

impl Thread {
    /// A chat whose agent is ready and has no prompt.
    fn idle() -> Thread {
        let next = NextPositions { thread: 1, turn: 1 };
        let mut thread = Thread {
            agent: ClaudeAgent::new(Path::new("/opt/adapters")),
            sent: SentRequests::default(),
            state: ChatState::asleep(Vec::new()),
            recorder: Recorder::new("chat".to_string(), "seg".to_string(), next),
            line: 0,
            rows: Vec::new(),
        };
        thread.take(Event::StartAsked(StartOptions {
            mode: "default".to_string(),
            model: None,
            effort: None,
        }));
        thread.take(Event::AgentReady { process: 1 });
        thread
    }

    /// A chat that has sent a prompt and waits for the reply.
    fn prompted() -> Thread {
        let mut thread = Thread::idle();
        thread.take(Event::PromptSubmitted {
            prompt_id: "prompt".to_string(),
        });
        thread
            .sent
            .note_sent(r#"{"id":"p-1","method":"session/prompt"}"#);
        thread
    }

    fn take(&mut self, event: Event) -> Vec<Effect> {
        let limits = Limits {
            stall: Duration::from_secs(300),
            long_running: Duration::from_secs(900),
            agent_marks_late_turn_end: self.agent.marks_late_turn_end(),
        };
        let now = Clocks {
            steady: SteadyTime(self.line * 100),
            wall: WallTime(1_800_000_000_000 + self.line * 100),
        };
        let step = step(&self.state, event, now, &limits).unwrap();
        self.state = step.state;
        for effect in &step.effects {
            if let Effect::Write(write) = effect {
                for write in self.recorder.record(write) {
                    self.save(write);
                }
            }
        }
        step.effects
    }

    fn hear(&mut self, message: &Value) -> Vec<Effect> {
        self.line += 1;
        let place = LinePlace {
            segment_id: "seg".to_string(),
            number: self.line,
        };
        let line = RawLine::new(place, &message.to_string());
        let mut effects = Vec::new();
        for event in read_line(&self.agent, &line, &mut self.sent, 1) {
            effects.extend(self.take(event));
        }
        effects
    }

    fn update(&mut self, session_id: &str, update: Value) {
        self.hear(&update_line(session_id, update));
    }

    fn save(&mut self, write: RecordWrite) {
        match write {
            RecordWrite::Row(patch) => {
                let row = self.row_mut(patch.table, &patch.id);
                for (name, value) in patch.fields {
                    row.fields.insert(name, value);
                }
            }
            RecordWrite::AppendText { message_id, text } => {
                self.row_mut(Table::Message, &message_id)
                    .text
                    .push_str(&text);
            }
            RecordWrite::ToolInput { id, text } | RecordWrite::ToolOutput { id, text } => {
                self.row_mut(Table::ToolCall, &id).text.push_str(&text);
            }
            _ => {}
        }
    }

    fn row_mut(&mut self, table: Table, id: &str) -> &mut Row {
        let known = self
            .rows
            .iter()
            .position(|row| row.table == table && row.id == id);
        let index = known.unwrap_or_else(|| {
            self.rows.push(Row {
                table,
                id: id.to_string(),
                fields: Map::new(),
                text: String::new(),
            });
            self.rows.len() - 1
        });
        &mut self.rows[index]
    }

    fn rows(&self, table: Table) -> Vec<&Row> {
        self.rows.iter().filter(|row| row.table == table).collect()
    }
}

// Lines

fn update_line(session_id: &str, update: Value) -> Value {
    json!({
        "jsonrpc": "2.0",
        "method": "session/update",
        "params": { "sessionId": session_id, "update": update },
    })
}

fn raw(message: &Value) -> RawLine {
    let place = LinePlace {
        segment_id: "seg".to_string(),
        number: 1,
    };
    RawLine::new(place, &message.to_string())
}

fn agent() -> ClaudeAgent {
    ClaudeAgent::new(Path::new("/opt/adapters"))
}

fn text(message_id: &str, text: &str) -> Value {
    json!({
        "sessionUpdate": "agent_message_chunk",
        "content": { "type": "text", "text": text },
        "messageId": message_id,
    })
}

/// The start of a tool call. `launch_id` is the `Agent` call of the subagent that makes it.
fn tool_call(tool: &str, id: &str, launch_id: Option<&str>) -> Value {
    let mut facts = json!({ "toolName": tool });
    if let Some(launch_id) = launch_id {
        facts["parentToolUseId"] = json!(launch_id);
    }
    json!({
        "_meta": { "claudeCode": facts },
        "toolCallId": id,
        "sessionUpdate": "tool_call",
        "name": tool,
        "rawInput": {},
        "status": "pending",
        "title": tool,
        "kind": "execute",
        "content": [],
    })
}

fn tool_end(id: &str, output: &str) -> Value {
    json!({
        "sessionUpdate": "tool_call_update",
        "toolCallId": id,
        "status": "completed",
        "rawOutput": output,
    })
}

fn subagent_starts() -> Value {
    json!({
        "sessionUpdate": "subagent_update",
        "sessionId": CHILD,
        "title": "Count the plants",
        "description": "Explore",
        "capabilities": { "cancel": {} },
        "state": { "state": "running" },
    })
}

/// A message between two sessions, as the sender's session and then the recipient's one get it.
fn session_message(id: &str, sender: &str, recipient: &str, text: &str) -> [Value; 2] {
    let copy = |holder: &str, other_id: &str| {
        let mut update = json!({
            "sessionUpdate": "session_message",
            "messageId": id,
            "senderSessionId": sender,
            "recipientSessionId": recipient,
            "content": [{ "type": "text", "text": text }],
        });
        update[other_id] = json!(id);
        update_line(holder, update)
    };
    [
        copy(sender, "recipientMessageId"),
        copy(recipient, "senderMessageId"),
    ]
}

/// The figures that end a piece of Claude's work.
fn end_mark() -> Value {
    json!({
        "sessionUpdate": "usage_update",
        "used": 5200,
        "size": 200_000,
        "cost": { "amount": 0.5, "currency": "USD" },
        "cumulativeUsage": { "totalTokens": 9000, "models": [] },
        "_meta": { "_claude/origin": { "kind": "task-notification" } },
    })
}

// Subagents

#[test]
fn a_subagent_with_its_own_session_has_its_prompt_its_work_and_its_answer() {
    let mut thread = Thread::prompted();
    thread.update(MAIN, subagent_starts());
    for line in session_message(LAUNCH, MAIN, CHILD, "Count them.") {
        thread.hear(&line);
    }
    thread.update(CHILD, tool_call("Bash", "toolu_1", Some(LAUNCH)));
    thread.update(CHILD, tool_end("toolu_1", "12"));
    for line in session_message("toolu_2", CHILD, MAIN, "There are 12.") {
        thread.hear(&line);
    }
    thread.update(
        MAIN,
        json!({
            "sessionUpdate": "subagent_update",
            "sessionId": CHILD,
            "state": { "state": "idle", "stopReason": "end_turn" },
        }),
    );
    thread.update(MAIN, text("msg_1", "12 plants."));

    let subagents = thread.rows(Table::Subagent);
    assert_eq!(subagents.len(), 1);
    let subagent = &subagents[0].fields;
    assert_eq!(subagent["title"], "Count the plants");
    assert_eq!(subagent["kind"], "Explore");
    assert_eq!(subagent["state"], "idle");
    assert_eq!(subagent["stop_reason"], "end_turn");
    let subagent_id = json!(subagents[0].id);

    let calls = thread.rows(Table::ToolCall);
    assert_eq!(calls.len(), 1);
    assert_eq!(calls[0].fields["subagent_id"], subagent_id);

    let messages: Vec<_> = thread
        .rows(Table::Message)
        .into_iter()
        .map(|row| (&row.fields["role"], &row.fields["subagent_id"], &*row.text))
        .collect();
    let (user, claude) = (json!("user"), json!("agent"));
    assert_eq!(
        messages,
        [
            (&user, &subagent_id, "Count them."),
            (&claude, &subagent_id, "There are 12."),
            (&claude, &Value::Null, "12 plants."),
        ]
    );
}

#[test]
fn a_subagent_inside_its_parents_session_fills_the_same_rows() {
    let mut thread = Thread::prompted();
    thread.update(MAIN, tool_call("Agent", LAUNCH, None));
    thread.update(
        MAIN,
        json!({
            "_meta": { "claudeCode": { "toolName": "Agent" } },
            "sessionUpdate": "tool_call_update",
            "toolCallId": LAUNCH,
            "rawInput": { "description": "Count the plants", "subagent_type": "Explore" },
        }),
    );
    assert!(thread.rows(Table::Subagent).is_empty());

    thread.update(MAIN, tool_call("Bash", "toolu_1", Some(LAUNCH)));
    // Neither the request nor the end of the call names the `Agent` call.
    thread.hear(&json!({
        "id": 0,
        "method": "session/request_permission",
        "params": {
            "sessionId": MAIN,
            "toolCall": { "toolCallId": "toolu_1", "status": "pending", "title": "Count" },
            "options": [{ "optionId": "allow-once", "name": "Yes", "kind": "allow_once" }],
        },
    }));
    thread.update(MAIN, tool_end("toolu_1", "12"));
    thread.update(MAIN, tool_call("Bash", "toolu_2", None));
    let subagents = thread.rows(Table::Subagent);
    assert_eq!(subagents.len(), 1);
    assert_eq!(subagents[0].fields["title"], "Count the plants");
    assert_eq!(subagents[0].fields["kind"], "Explore");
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
            (&json!(LAUNCH), &Value::Null),
            (&json!("toolu_1"), &subagent_id),
            (&json!("toolu_2"), &Value::Null),
        ]
    );
    let approval = &thread.rows(Table::Approval)[0].fields;
    assert_eq!(approval["subagent_id"], subagent_id);
    let call = thread.rows(Table::ToolCall)[1];
    assert_eq!(approval["tool_call_id"], json!(call.id));
    assert_ne!(call.fields["ended_at"], Value::Null);

    thread.update(MAIN, tool_end(LAUNCH, "12 plants"));
    assert_eq!(thread.rows(Table::Subagent)[0].fields["state"], "idle");

    // An `Agent` call that was refused has started nothing.
    thread.update(MAIN, tool_call("Agent", "toolu_3", None));
    thread.update(MAIN, tool_end("toolu_3", "Refused"));
    assert_eq!(thread.rows(Table::Subagent).len(), 1);
}

#[test]
fn a_subagents_settings_do_not_replace_the_chats() {
    let mut thread = Thread::prompted();
    let options = |model: &str| {
        json!({
            "sessionUpdate": "config_option_update",
            "configOptions": [{ "id": "model", "currentValue": model }],
        })
    };
    thread.update(MAIN, options("opus"));
    thread.update(MAIN, subagent_starts());
    thread.update(CHILD, options("haiku"));
    thread.update(
        CHILD,
        json!({ "sessionUpdate": "plan", "entries": [{ "content": "Count" }] }),
    );

    let segment = &thread.rows(Table::Segment)[0].fields;
    assert_eq!(segment["options"][0]["currentValue"], "opus");
    assert!(!thread.rows(Table::Turn)[0].fields.contains_key("plan"));
}

#[test]
fn a_subagent_of_a_subagent_names_its_parent() {
    let mut thread = Thread::prompted();
    thread.update(MAIN, subagent_starts());
    thread.update(
        CHILD,
        json!({ "sessionUpdate": "subagent_update", "sessionId": "grandchild" }),
    );
    for line in session_message("toolu_3", CHILD, "grandchild", "Look here.") {
        thread.hear(&line);
    }
    let nested = thread.rows(Table::Subagent)[1];
    assert_eq!(nested.fields["extra"]["parentSessionId"], CHILD);
    let messages = thread.rows(Table::Message);
    assert_eq!(messages.len(), 1);
    assert_eq!(messages[0].fields["subagent_id"], json!(nested.id));
}

#[test]
fn a_new_process_starts_with_no_subagents() {
    let agent = agent();
    let mut sent = SentRequests::default();
    let options = update_line(
        CHILD,
        json!({ "sessionUpdate": "config_option_update", "configOptions": [] }),
    );
    let is_subagents = |translated: &Translated| {
        matches!(translated, Translated::Update(changes)
            if matches!(changes.as_slice(), [crate::change::Change::Subagent(_)]))
    };
    agent.translate(&raw(&update_line(MAIN, subagent_starts())), &sent);
    assert!(is_subagents(&agent.translate(&raw(&options), &sent)));

    sent.note_sent(r#"{"id":1,"method":"initialize"}"#);
    agent.translate(&raw(&json!({ "id": 1, "result": {} })), &sent);
    assert!(!is_subagents(&agent.translate(&raw(&options), &sent)));
}

/// Kinds of line, by number, and whether each comes in the subagent's session.
fn some_lines() -> impl Strategy<Value = Vec<(usize, bool)>> {
    proptest::collection::vec((0usize..7, any::<bool>()), 1..24)
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(128))]

    /// Whatever the order, each word reaches a row, and what a subagent says of its session never reaches the chat's.
    #[test]
    fn nothing_a_subagent_says_is_lost_or_lands_on_the_chat(lines in some_lines()) {
        let mut thread = Thread::prompted();
        thread.update(MAIN, subagent_starts());
        for (index, (kind, in_child)) in lines.into_iter().enumerate() {
            let word = format!("word-{index}-end");
            let session_id = if in_child { CHILD } else { MAIN };
            let messages = match kind {
                0 => vec![update_line(session_id, text(&word, &word))],
                1 => vec![update_line(session_id, tool_call("Bash", &word, in_child.then_some(LAUNCH)))],
                2 => vec![update_line(MAIN, tool_call("Bash", &word, Some("toolu_other")))],
                3 => session_message(&word, MAIN, CHILD, &word).to_vec(),
                4 => session_message(&word, CHILD, MAIN, &word).to_vec(),
                5 => vec![update_line(session_id, json!({ "sessionUpdate": "made_up", "value": word }))],
                _ => vec![update_line(CHILD, json!({ "sessionUpdate": "config_option_update", "configOptions": [word] }))],
            };
            for message in &messages {
                thread.hear(message);
            }
            let holds_word = |row: &&Row| {
                row.text.contains(&word) || json!(row.fields).to_string().contains(&word)
            };
            prop_assert!(thread.rows.iter().any(|row| holds_word(&row)), "{messages:?}");
            if kind == 6 {
                let on_chat = thread.rows(Table::Segment).iter().any(holds_word);
                prop_assert!(!on_chat);
            }
        }
    }
}

// Turns

#[test]
fn work_that_claude_starts_by_itself_is_a_turn_that_ends_with_its_mark() {
    let mut thread = Thread::idle();
    // The figures come first, and don't open a turn.
    let figures = json!({ "sessionUpdate": "usage_update", "used": 5000, "size": 200_000 });
    thread.update(MAIN, figures.clone());
    assert_eq!(thread.state.phase, Phase::Idle);
    thread.update(MAIN, text("msg_1", "The command "));
    thread.update(MAIN, figures);
    thread.update(MAIN, text("msg_1", "has finished."));
    assert_eq!(thread.state.phase, Phase::Running);
    thread.update(MAIN, end_mark());
    assert_eq!(thread.state.phase, Phase::Idle);

    let turns = thread.rows(Table::Turn);
    assert_eq!(turns.len(), 1);
    assert_eq!(turns[0].fields["kind"], "late");
    assert_eq!(turns[0].fields["status"], "ended");
    let usage = &thread.rows(Table::Usage)[0].fields;
    assert_eq!(usage["turn_id"], json!(turns[0].id));
    assert_eq!(usage["context_used"], 5200);
    assert_eq!(usage["cost"], 0.5);
    assert_eq!(usage["extra"]["cumulativeUsage"]["totalTokens"], 9000);
}

#[test]
fn the_mark_does_not_end_the_turn_of_a_prompt() {
    let mut thread = Thread::prompted();
    thread.update(MAIN, end_mark());
    assert_eq!(thread.state.phase, Phase::Running);
    thread.hear(&json!({ "id": "p-1", "result": { "stopReason": "end_turn" } }));
    assert_eq!(thread.state.phase, Phase::Idle);
}

#[test]
fn a_question_is_answered_with_the_values_of_its_form() {
    let mut thread = Thread::prompted();
    thread.update(MAIN, tool_call("AskUserQuestion", "toolu_1", None));
    let form = json!({
        "type": "object",
        "properties": {
            "question_0": {
                "type": "string",
                "title": "Colour",
                "oneOf": [{ "const": "Red", "title": "Red" }, { "const": "Blue", "title": "Blue" }],
            },
            "question_0_custom": { "type": "string", "title": "Other" },
        },
    });
    thread.hear(&json!({
        "id": 0,
        "method": "elicitation/create",
        "params": {
            "mode": "form",
            "sessionId": MAIN,
            "toolCallId": "toolu_1",
            "message": "Which colour?",
            "requestedSchema": form,
        },
    }));
    let question = thread.rows(Table::Question)[0];
    assert_eq!(question.fields["options"], form);
    assert_eq!(question.fields["extra"]["message"], "Which colour?");
    let call = thread.rows(Table::ToolCall)[0];
    assert_eq!(question.fields["tool_call_id"], json!(call.id));

    let values = Map::from_iter([("question_0".to_string(), json!("Blue"))]);
    let answer = Answer::Filled { values };
    let row_id = question.id.clone();
    let effects = thread.take(Event::RequestAnswered { row_id, answer });
    let reply = effects.iter().find_map(|effect| match effect {
        Effect::SendAnswer { answer, .. } => Some(answer.to_reply(RequestKind::Question)),
        _ => None,
    });
    let accepted = json!({ "action": "accept", "content": { "question_0": "Blue" } });
    assert_eq!(reply, Some(accepted));
}

#[test]
fn fields_of_claudes_own_stay_with_the_usage() {
    let mut thread = Thread::prompted();
    let own = json!({
        "_claude/rateLimit": { "rateLimitType": "five_hour", "utilization": 0.2 },
        "_claude/madeUp": [1, 2],
    });
    let update = json!({ "sessionUpdate": "usage_update", "used": 1, "size": 2, "_meta": own });
    let line = update_line(MAIN, update);
    assert_eq!(thread.agent.quota(&raw(&line)), None);
    thread.hear(&line);
    assert_eq!(thread.rows(Table::Usage)[0].fields["extra"]["_meta"], own);
}

// What Claude offers

#[test]
fn reads_the_plans_meters() {
    let line = json!({
        "method": "quota/status_update",
        "params": { "pools": [
            {
                "poolId": "plan",
                "label": "Plan usage",
                "url": "https://example.com/usage",
                "state": "available",
                "meters": [
                    {
                        "meterId": "five_hour",
                        "label": "5-hour limit",
                        "usedPercent": 25,
                        "window": "PT5H",
                        "resetsAt": "2030-01-01T05:00:00.000Z",
                        "status": "ok",
                    },
                    { "meterId": "seven_day", "label": "Weekly limit", "usedPercent": 56.5, "window": "P7D" },
                ],
            },
            { "poolId": "extra_usage", "state": "unavailable", "meters": [] },
            { "label": "A pool with no ID" },
        ] },
    });
    let pools = agent().quota(&raw(&line)).unwrap();
    assert_eq!(pools.len(), 2);
    assert_eq!(pools[0].extra["url"], "https://example.com/usage");
    let [five_hours, week] = pools[0].meters.as_slice() else {
        panic!("not two meters: {pools:?}");
    };
    assert_eq!(five_hours.used_percent, Some(25.0));
    assert_eq!(five_hours.window.as_deref(), Some("PT5H"));
    let resets_at = Some("2030-01-01T05:00:00.000Z");
    assert_eq!(five_hours.resets_at.as_deref(), resets_at);
    assert_eq!(week.used_percent, Some(56.5));
    assert_eq!(week.resets_at, None);
    assert_eq!(pools[1].state.as_deref(), Some("unavailable"));
    assert!(pools[1].meters.is_empty());
}

#[test]
fn reads_the_account_in_use() {
    let account = |params: Value| {
        let line = json!({ "method": "auth/status_update", "params": params });
        agent().account(&raw(&line)).unwrap()
    };
    let signed_in = account(json!({
        "state": "authenticated",
        "accounts": [
            { "label": "Claude Pro", "active": false },
            { "label": "Claude Max", "active": true, "email": "someone@example.com" },
        ],
    }));
    let expected = Account {
        sign_in: SignIn::Ready,
        plan: Some("Claude Max".to_string()),
    };
    assert_eq!(signed_in, expected);
    let signed_out = account(json!({ "state": "unauthenticated" }));
    assert_eq!(signed_out.sign_in, SignIn::Needed);
    assert_eq!(signed_out.plan, None);
}

#[test]
fn finds_the_settings_among_the_options() {
    let options = json!([
        { "id": "model", "category": "model", "currentValue": "opus" },
        { "id": "effort", "category": "thought_level", "currentValue": "medium" },
        { "id": "ultracode", "category": "model_config", "currentValue": "off" },
        { "id": "mode", "category": "mode", "currentValue": "auto" },
        { "id": "agent", "currentValue": "default" },
    ]);
    let settings = agent().settings(&options);
    assert_eq!(settings.model.as_ref(), Some(&options[0]));
    assert_eq!(settings.effort.as_ref(), Some(&options[1]));
    assert_eq!(settings.mode.as_ref(), Some(&options[3]));
    assert_eq!(agent().standard.settings(&options), settings);
    // Some models have no effort.
    assert_eq!(agent().settings(&json!([])).effort, None);
}

#[test]
fn only_a_missing_session_counts_as_gone() {
    let gone = json!({ "code": -32002, "message": "Resource not found", "data": { "sessionId": "made-up" } });
    assert!(agent().session_is_gone(&gone));
    let failed = json!({ "code": -32603, "message": "Internal error" });
    assert!(!agent().session_is_gone(&failed));
}

#[test]
fn reads_outside_chats_only_when_the_adapter_says_so() {
    let initialized = json!({ "_meta": { "sessionRead": { "supported": true } } });
    assert!(agent().reads_outside_chats(&initialized));
    assert!(!agent().reads_outside_chats(&json!({ "agentCapabilities": {} })));
}

#[test]
fn asks_for_what_the_record_needs_and_offers_no_files_or_terminal() {
    let capabilities = json!({
        "fs": { "readTextFile": false, "writeTextFile": false },
        "terminal": false,
        "elicitation": { "form": {} },
        "subagents": {},
        "session": { "cursors": {} },
    });
    assert_eq!(agent().client_capabilities(), capabilities);
}
