//! A chat for the tests of each agent.

use std::time::Duration;

use serde_json::{Map, Value, json};

use crate::agent::{Agent, read_line};
use crate::change::RecordWrite;
use crate::chat::{
    ChatState, Clocks, Effect, Event, Limits, StartOptions, SteadyTime, WallTime, step,
};
use crate::line::{LinePlace, RawLine, SentRequests};
use crate::record::{HoldReason, Table};
use crate::recorder::{NextPositions, Recorder};

/// A chat that hears lines from an agent, and the rows they make.
pub struct Thread {
    pub agent: Box<dyn Agent>,
    sent: SentRequests,
    pub state: ChatState,
    recorder: Recorder,
    line: i64,
    pub rows: Vec<Row>,
}

pub struct Row {
    pub table: Table,
    pub id: String,
    pub fields: Map<String, Value>,
    /// What a message says.
    pub text: String,
}

impl Thread {
    /// A chat whose agent is ready and has no prompt.
    pub fn idle(agent: impl Agent + 'static) -> Thread {
        let next = NextPositions { thread: 1, turn: 1 };
        let mut thread = Thread {
            agent: Box::new(agent),
            sent: SentRequests::default(),
            state: ChatState::asleep(Vec::new(), HoldReason::AgentStopped),
            recorder: Recorder::new("chat".to_string(), "seg".to_string(), next),
            line: 0,
            rows: Vec::new(),
        };
        thread.take(Event::StartAsked(StartOptions {
            mode: "default".to_string(),
            model: None,
            effort: None,
            is_shared: false,
        }));
        thread.take(Event::AgentReady { process: 1 });
        thread
    }

    /// A chat that has sent a prompt and waits for the reply.
    pub fn prompted(agent: impl Agent + 'static) -> Thread {
        let mut thread = Thread::idle(agent);
        thread.take(Event::PromptSubmitted {
            prompt_id: "prompt".to_string(),
            into_turn: false,
        });
        thread
            .sent
            .note_sent(r#"{"id":"p-1","method":"session/prompt"}"#);
        thread
    }

    pub fn take(&mut self, event: Event) -> Vec<Effect> {
        let limits = Limits {
            stall: Duration::from_secs(300),
            long_running: Duration::from_secs(900),
            agent_marks_late_turn_end: self.agent.marks_late_turn_end(),
            allows_own_wait: false,
            takes_messages: false,
            keeps_messages_for_requests: false,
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

    pub fn hear(&mut self, message: &Value) -> Vec<Effect> {
        self.line += 1;
        let place = LinePlace {
            segment_id: "seg".to_string(),
            number: self.line,
        };
        let line = RawLine::new(place, &message.to_string());
        let mut effects = Vec::new();
        for event in read_line(self.agent.as_ref(), &line, &mut self.sent, 1) {
            effects.extend(self.take(event));
        }
        effects
    }

    pub fn update(&mut self, session_id: &str, update: Value) {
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
            RecordWrite::ToolInput { id, text } => self.set_field(&id, "input", text),
            RecordWrite::ToolOutput { id, text, .. } => self.set_field(&id, "output", text),
            RecordWrite::AppendToolOutput { id, text } => {
                let row = self.row_mut(Table::ToolCall, &id);
                let mut output = row
                    .fields
                    .get("output")
                    .and_then(Value::as_str)
                    .unwrap_or_default()
                    .to_string();
                output.push_str(&text);
                row.fields.insert("output".to_string(), json!(output));
            }
            _ => {}
        }
    }

    fn set_field(&mut self, tool_call: &str, name: &str, text: String) {
        let row = self.row_mut(Table::ToolCall, tool_call);
        row.fields.insert(name.to_string(), json!(text));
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

    pub fn rows(&self, table: Table) -> Vec<&Row> {
        self.rows.iter().filter(|row| row.table == table).collect()
    }
}

pub fn update_line(session_id: &str, update: Value) -> Value {
    json!({
        "jsonrpc": "2.0",
        "method": "session/update",
        "params": { "sessionId": session_id, "update": update },
    })
}

pub fn raw(message: &Value) -> RawLine {
    let place = LinePlace {
        segment_id: "seg".to_string(),
        number: 1,
    };
    RawLine::new(place, &message.to_string())
}
