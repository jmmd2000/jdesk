//! Turns the changes of a chat into writes to its rows.
//!
//! The recorder knows which row each tool call, subagent and open message has, and gives new rows their place in the
//! thread. It holds this for one segment. A chat that wakes gets a new one, because nothing is open while it sleeps.

use std::collections::{BTreeMap, HashMap};

use serde_json::{Map, Value, json};

use crate::change::{
    Change, MessagePiece, NewRequest, RecordWrite, RequestKind, SubagentChange, ToolCallChange,
    ToolKey, TurnClose, UsageChange, Write,
};
use crate::line::LinePlace;
use crate::record::{Patch, Role, Table, TurnKind};
use crate::standing_question::StandingQuestion;
use crate::summary::OLD_PROMPT;

/// The longest line of `chat.activity`, in bytes.
const LONGEST_ACTIVITY: usize = 200;

/// The longest text kept inside `extra`, in bytes. The trace has the whole of it.
const LONGEST_EXTRA_TEXT: usize = 4096;

/// The positions that the next thread row of a chat and the next turn of its segment get.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NextPositions {
    pub thread: i64,
    pub turn: i64,
}

/// What a segment has that the lines to come may still be about.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct EarlierRows {
    /// The last turn.
    pub turn_id: Option<String>,
    /// The row IDs of the tool calls that have not ended.
    pub tool_calls: Vec<(ToolKey, String)>,
    /// The session ID and the row ID of each subagent.
    pub subagents: Vec<(String, String)>,
}

#[derive(Debug)]
pub struct Recorder {
    chat_id: String,
    segment_id: String,
    next: NextPositions,
    /// The newest row of each tool call.
    tool_calls: HashMap<ToolKey, ToolCallRow>,
    /// Row IDs by the subagent's session ID.
    subagents: HashMap<String, String>,
    /// The message each session is writing now, by session ID.
    open_messages: BTreeMap<String, OpenMessage>,
    /// Row IDs by turn and subagent.
    usage: HashMap<(String, Option<String>), String>,
    last_turn_id: Option<String>,
    is_writing_summary: bool,
    /// What the next turn sends before its prompt.
    handover: Option<String>,
}

#[derive(Debug)]
struct OpenMessage {
    id: String,
    role: Role,
    /// The row of the subagent that writes it.
    subagent_id: Option<String>,
    agent_message_id: Option<String>,
    other_content: Vec<Value>,
    /// The first line that says something, as far as it has come.
    first_line: FirstLine,
}

#[derive(Debug, Default)]
struct FirstLine {
    text: String,
    is_whole: bool,
}

impl FirstLine {
    fn add(&mut self, text: &str) {
        for character in text.chars() {
            if self.is_whole {
                return;
            }
            if character == '\n' {
                self.is_whole = !self.text.trim().is_empty();
                continue;
            }
            self.text.push(character);
            self.is_whole = self.text.len() >= LONGEST_ACTIVITY;
        }
    }
}

#[derive(Debug)]
struct ToolCallRow {
    id: String,
    has_ended: bool,
    /// What the agent has said of the call so far, for an approval that names only the call's ID.
    kind: String,
    title: String,
    command: Option<String>,
    locations: Vec<String>,
}

/// What the changes of one `Write` share.
struct Context<'a> {
    turn_id: Option<&'a str>,
    line: Option<&'a LinePlace>,
    at: i64,
}

impl<'a> Context<'a> {
    /// The turn and the line, which a row made from a line needs.
    fn turn_and_line(&self) -> Option<(&'a str, &'a LinePlace)> {
        Some((self.turn_id?, self.line?))
    }
}

impl Recorder {
    pub fn new(chat_id: String, segment_id: String, next: NextPositions) -> Recorder {
        Recorder {
            chat_id,
            segment_id,
            next,
            tool_calls: HashMap::new(),
            subagents: HashMap::new(),
            open_messages: BTreeMap::new(),
            usage: HashMap::new(),
            last_turn_id: None,
            is_writing_summary: false,
            handover: None,
        }
    }

    pub fn chat_id(&self) -> &str {
        &self.chat_id
    }

    /// Goes on with rows that another recorder has made.
    pub fn with_earlier(mut self, rows: EarlierRows) -> Recorder {
        for (key, id) in rows.tool_calls {
            let call = ToolCallRow {
                id,
                has_ended: false,
                kind: "other".to_string(),
                title: "Tool call".to_string(),
                command: None,
                locations: Vec::new(),
            };
            self.tool_calls.insert(key, call);
        }
        self.subagents.extend(rows.subagents);
        self.last_turn_id = rows.turn_id;
        self
    }

    /// Goes on with a new process in the same segment. Nothing of the one before is open any more.
    pub fn wake(&mut self) {
        *self = Recorder::new(self.chat_id.clone(), self.segment_id.clone(), self.next);
    }

    /// Goes on in another segment of the same chat, in which nothing is known yet.
    pub fn start_segment(&mut self, segment_id: String) {
        let next = NextPositions {
            thread: self.next.thread,
            turn: 1,
        };
        *self = Recorder::new(self.chat_id.clone(), segment_id, next);
    }

    pub fn record(&mut self, write: &Write) -> Vec<RecordWrite> {
        let context = Context {
            turn_id: write.turn_id.as_deref(),
            line: write.line.as_ref(),
            at: write.at,
        };
        let mut writes = Vec::new();
        for change in &write.changes {
            self.record_change(&context, change, &mut writes);
        }
        writes
    }

    fn record_change(&mut self, context: &Context, change: &Change, writes: &mut Vec<RecordWrite>) {
        match change {
            Change::Message(piece) => self.message(context, piece, writes),
            Change::ToolCall(tool_call) => self.tool_call(context, tool_call, writes),
            Change::Subagent(subagent) => self.subagent(context, subagent, writes),
            Change::Plan(entries) => self.plan(context, entries, writes),
            Change::Commands(commands) => {
                writes.push(self.segment_row(json!({ "commands": commands })));
            }
            Change::Options(options) => {
                writes.push(self.segment_row(json!({ "options": options })));
            }
            Change::Chosen(chosen) => {
                let fields: Map<String, Value> = into_fields(json!(chosen))
                    .into_iter()
                    .filter(|(_, value)| !value.is_null())
                    .collect();
                if !fields.is_empty() {
                    writes.push(self.chat_row(Value::Object(fields)));
                }
            }
            Change::Title(title) => writes.push(self.chat_row(json!({ "title": title }))),
            Change::Usage(usage) => self.usage(context, usage, writes),
            Change::Quota(meters) => writes.push(RecordWrite::Quota {
                segment_id: self.segment_id.clone(),
                meters: meters.clone(),
            }),
            Change::Account(account) => writes.push(RecordWrite::Account {
                segment_id: self.segment_id.clone(),
                account: account.clone(),
            }),
            Change::TurnExtra(extra) => writes.push(self.turn_or_segment_extra(context, extra)),
            Change::SegmentExtra(extra) => writes.push(self.segment_extra(extra)),
            Change::Unknown { kind, fields } => {
                writes.push(self.keep_aside(context, kind, json!(fields)));
            }
            Change::Handover(text) => self.handover = Some(text.clone()),
            Change::TurnOpened(kind) => self.turn_opened(context, *kind, writes),
            Change::PastTurnOpened(kind) => self.turn_row_opened(context, *kind, writes),
            Change::TurnClosed(close) => self.turn_closed(context, close, writes),
            Change::TurnStalled(stalled) => {
                writes.extend(turn_row(context, json!({ "stalled": stalled })));
            }
            Change::TurnSlept => writes.extend(turn_row(context, json!({ "slept": true }))),
            Change::ToolCallLongRunning(key) => {
                if let Some(call) = self.tool_calls.get(key) {
                    let fields = json!({ "long_running": true });
                    writes.push(row(Table::ToolCall, &call.id, fields));
                }
            }
            Change::ToolCallCancelled(key) => {
                if let Some(call) = self.tool_calls.get_mut(key) {
                    call.has_ended = true;
                    let fields = json!({ "status": "cancelled", "ended_at": context.at });
                    writes.push(row(Table::ToolCall, &call.id, fields));
                }
            }
            Change::RequestOpened(request) => self.request_opened(context, request, writes),
            Change::QuestionStands(question) => self.question_stands(context, question, writes),
            Change::RequestAnswered {
                row_id,
                kind,
                answer,
            } => {
                let fields = json!({ "answer": answer.to_column(), "answered_at": context.at });
                writes.push(row(kind.table(), row_id, fields));
            }
            Change::PromptRemoved { prompt_id } => {
                writes.push(RecordWrite::DropPrompt {
                    prompt_id: prompt_id.clone(),
                });
            }
            Change::PromptGoesIn { prompt_id, goes_in } => {
                let fields = json!({ "goes_in": goes_in });
                writes.push(row(Table::QueuedPrompt, prompt_id, fields));
            }
            Change::PromptWentIn { prompt_id } => {
                if let Some(turn_id) = context.turn_id {
                    let message = self.prompt_message(turn_id, prompt_id);
                    let prompt_id = prompt_id.clone();
                    writes.push(RecordWrite::TakePrompt { prompt_id, message });
                }
            }
            Change::LastError(reason) => {
                writes.push(self.chat_row(json!({ "last_error": reason })));
            }
            Change::CutShort => {
                self.open_messages.clear();
                writes.push(RecordWrite::CutShort {
                    chat_id: self.chat_id.clone(),
                });
            }
        }
    }

    // Turns

    fn turn_opened(&mut self, context: &Context, kind: TurnKind, writes: &mut Vec<RecordWrite>) {
        let Some(turn_id) = context.turn_id else {
            return;
        };
        self.turn_row_opened(context, kind, writes);
        if kind != TurnKind::Late {
            self.prompt_sent(turn_id, kind, writes);
        }
        writes.push(self.chat_row(json!({ "last_activity_at": context.at })));
    }

    fn turn_row_opened(
        &mut self,
        context: &Context,
        kind: TurnKind,
        writes: &mut Vec<RecordWrite>,
    ) {
        let Some(turn_id) = context.turn_id else {
            return;
        };
        let position = self.next.turn;
        self.next.turn += 1;
        self.last_turn_id = Some(turn_id.to_string());
        self.is_writing_summary = kind == TurnKind::Summary;
        writes.push(row(
            Table::Turn,
            turn_id,
            json!({
                "segment_id": self.segment_id,
                "position": position,
                "kind": kind,
                "status": "running",
                "started_at": context.at,
            }),
        ));
    }

    fn prompt_sent(&mut self, turn_id: &str, kind: TurnKind, writes: &mut Vec<RecordWrite>) {
        if let Some(text) = self.handover.take() {
            self.handover_message(turn_id, &text, writes);
        }
        let mut message = self.prompt_message(turn_id, turn_id);
        if kind == TurnKind::Summary {
            let text = json!(OLD_PROMPT);
            message.fields.insert("text".to_string(), text);
            writes.push(RecordWrite::Row(message));
        } else {
            let prompt_id = turn_id.to_string();
            writes.push(RecordWrite::TakePrompt { prompt_id, message });
        }
    }

    fn prompt_message(&mut self, turn_id: &str, prompt_id: &str) -> Patch {
        let fields = json!({
            "turn_id": turn_id,
            "chat_id": self.chat_id,
            "position": self.take_position(),
            "role": Role::User,
            "final": true,
        });
        patch(Table::Message, &format!("{prompt_id}-message"), fields)
    }

    fn handover_message(&mut self, turn_id: &str, text: &str, writes: &mut Vec<RecordWrite>) {
        let fields = json!({
            "turn_id": turn_id,
            "chat_id": self.chat_id,
            "position": self.take_position(),
            "role": Role::Handover,
            "text": text,
            "final": true,
        });
        writes.push(row(Table::Message, &format!("{turn_id}-handover"), fields));
        let sent = json!({ "handover_pending": false, "handover_text": null });
        writes.push(self.segment_row(sent));
    }

    fn turn_closed(&mut self, context: &Context, close: &TurnClose, writes: &mut Vec<RecordWrite>) {
        for message in std::mem::take(&mut self.open_messages).into_values() {
            self.close_message(message, writes);
        }
        let fields = json!({
            "status": close.status,
            "stalled": false,
            "stop_reason": close.stop_reason,
            "error": close.error,
            "cancel_step": close.cancel_step,
            "ended_at": context.at,
        });
        writes.extend(turn_row(context, fields));
        writes.push(self.chat_row(json!({ "last_activity_at": context.at })));
    }

    fn plan(&self, context: &Context, entries: &Value, writes: &mut Vec<RecordWrite>) {
        match turn_row(context, json!({ "plan": entries })) {
            Some(write) => writes.push(write),
            None => writes.push(self.keep_aside(context, "plan", entries.clone())),
        }
    }

    // Messages

    fn message(&mut self, context: &Context, piece: &MessagePiece, writes: &mut Vec<RecordWrite>) {
        let Some((turn_id, line)) = context.turn_and_line() else {
            writes.push(self.keep_aside(context, "message", json!(piece)));
            return;
        };
        let continues = self
            .open_messages
            .get(&piece.session_id)
            .is_some_and(|open| {
                open.role == piece.role && open.agent_message_id == piece.agent_message_id
            });
        if !continues {
            self.start_message(turn_id, line, piece, writes);
        }
        let Some(open) = self.open_messages.get_mut(&piece.session_id) else {
            return;
        };

        let mut extra = piece.extra.clone();
        if let Some(content) = &piece.other_content {
            open.other_content.push(content.clone());
            extra.insert("content".to_string(), json!(open.other_content));
        }
        if !extra.is_empty() {
            writes.push(extra_row(Table::Message, &open.id, &extra));
        }
        if let Some(image) = &piece.image {
            writes.push(RecordWrite::Images {
                table: Table::Message,
                id: open.id.clone(),
                images: vec![image.clone()],
            });
        }
        if !piece.text.is_empty() {
            open.first_line.add(&piece.text);
            writes.push(RecordWrite::AppendText {
                message_id: open.id.clone(),
                text: piece.text.clone(),
            });
        }
    }

    fn start_message(
        &mut self,
        turn_id: &str,
        line: &LinePlace,
        piece: &MessagePiece,
        writes: &mut Vec<RecordWrite>,
    ) {
        self.finish_message(&piece.session_id, writes);
        let id = line.row_id(Table::Message);
        let fields = json!({
            "turn_id": turn_id,
            "chat_id": self.chat_id,
            "position": self.take_position(),
            "role": piece.role,
            "subagent_id": self.subagents.get(&piece.session_id),
            "agent_message_id": piece.agent_message_id,
        });
        writes.push(row(Table::Message, &id, fields));
        let open = OpenMessage {
            id,
            role: piece.role,
            subagent_id: self.subagents.get(&piece.session_id).cloned(),
            agent_message_id: piece.agent_message_id.clone(),
            other_content: Vec::new(),
            first_line: FirstLine::default(),
        };
        self.open_messages.insert(piece.session_id.clone(), open);
    }

    /// Ends the message a session is writing, because something else follows it in the thread.
    fn finish_message(&mut self, session_id: &str, writes: &mut Vec<RecordWrite>) {
        if let Some(message) = self.open_messages.remove(session_id) {
            self.close_message(message, writes);
        }
    }

    /// A reply of the agent becomes what the chat did last. One of a subagent does not, and neither does a summary.
    fn close_message(&self, message: OpenMessage, writes: &mut Vec<RecordWrite>) {
        writes.push(RecordWrite::FinishMessage {
            message_id: message.id,
        });
        if let Some(id) = &message.subagent_id {
            // The subagent's row has the start of what it was asked and of its answer, so it is sent again.
            writes.push(row(Table::Subagent, id, json!({})));
            return;
        }
        let line = message.first_line.text.trim();
        if message.role == Role::Agent && !self.is_writing_summary && !line.is_empty() {
            writes.push(self.chat_row(json!({ "activity": line })));
        }
    }

    // Tool calls

    fn tool_call(
        &mut self,
        context: &Context,
        change: &ToolCallChange,
        writes: &mut Vec<RecordWrite>,
    ) {
        let mut fields = Map::new();
        // An agent may use an ID again once its call has ended. A line that starts a call then starts another one.
        let known = self
            .tool_calls
            .get(&change.key())
            .filter(|call| !(change.starts_call && call.has_ended));
        let id = match known {
            Some(call) => call.id.clone(),
            None => {
                let Some((turn_id, line)) = context.turn_and_line() else {
                    writes.push(self.keep_aside(context, "tool_call", json!(change)));
                    return;
                };
                self.finish_message(&change.session_id, writes);
                let id = line.row_id(Table::ToolCall);
                let title = change.extra.get("name").and_then(Value::as_str);
                let call = ToolCallRow {
                    id: id.clone(),
                    has_ended: false,
                    kind: "other".to_string(),
                    title: title.unwrap_or("Tool call").to_string(),
                    command: None,
                    locations: Vec::new(),
                };
                fields = self.new_tool_call(turn_id, context.at, change, &call.title);
                self.tool_calls.insert(change.key(), call);
                id
            }
        };

        for (name, value) in [
            ("kind", &change.kind),
            ("title", &change.title),
            ("status", &change.status),
        ] {
            if let Some(value) = value {
                fields.insert(name.to_string(), json!(value));
            }
        }
        if let Some(locations) = &change.locations {
            fields.insert("locations".to_string(), json!(locations));
        }
        if let Some(is_running) = change.is_running() {
            let ended_at = (!is_running).then_some(context.at);
            fields.insert("ended_at".to_string(), json!(ended_at));
            if let Some(call) = self.tool_calls.get_mut(&change.key()) {
                call.has_ended = !is_running;
            }
        }
        if !change.extra.is_empty() {
            fields.insert("extra".to_string(), shortened(&change.extra));
        }
        if !fields.is_empty() {
            writes.push(row(Table::ToolCall, &id, Value::Object(fields)));
        }
        write_tool_content(&id, change, writes);
        self.note_tool_call(change, writes);
    }

    /// Keeps what the change says of the call. A call with a new name becomes what the chat does now.
    fn note_tool_call(&mut self, change: &ToolCallChange, writes: &mut Vec<RecordWrite>) {
        let Some(call) = self.tool_calls.get_mut(&change.key()) else {
            return;
        };
        call.note(change);
        let has_name = change.starts_call || change.title.is_some();
        if has_name && !self.subagents.contains_key(&change.session_id) {
            let activity = shortened_line(&call.title);
            writes.push(self.chat_row(json!({ "activity": activity })));
        }
    }

    fn new_tool_call(
        &mut self,
        turn_id: &str,
        at: i64,
        change: &ToolCallChange,
        title: &str,
    ) -> Map<String, Value> {
        let fields = json!({
            "turn_id": turn_id,
            "chat_id": self.chat_id,
            "position": self.take_position(),
            "agent_tool_id": change.agent_tool_id,
            "subagent_id": self.subagents.get(&change.session_id),
            "title": title,
            "started_at": at,
        });
        into_fields(fields)
    }

    // Subagents, usage and requests

    fn subagent(
        &mut self,
        context: &Context,
        change: &SubagentChange,
        writes: &mut Vec<RecordWrite>,
    ) {
        let mut fields = Map::new();
        let id = match self.subagents.get(&change.agent_session_id) {
            Some(id) => id.clone(),
            None => {
                let Some((turn_id, line)) = context.turn_and_line() else {
                    writes.push(self.keep_aside(context, "subagent", json!(change)));
                    return;
                };
                let id = line.row_id(Table::Subagent);
                self.subagents
                    .insert(change.agent_session_id.clone(), id.clone());
                fields = into_fields(json!({
                    "chat_id": self.chat_id,
                    "turn_id": turn_id,
                    "agent_session_id": change.agent_session_id,
                    "state": "running",
                    "started_at": context.at,
                }));
                id
            }
        };
        for (name, value) in [
            ("agent_tool_id", &change.agent_tool_id),
            ("title", &change.title),
            ("kind", &change.kind),
            ("state", &change.state),
            ("stop_reason", &change.stop_reason),
        ] {
            if let Some(value) = value {
                fields.insert(name.to_string(), json!(value));
            }
        }
        if let Some(state) = &change.state {
            let ended_at = (state == "idle").then_some(context.at);
            fields.insert("ended_at".to_string(), json!(ended_at));
        }
        if !change.extra.is_empty() {
            fields.insert("extra".to_string(), shortened(&change.extra));
        }
        if !fields.is_empty() {
            writes.push(row(Table::Subagent, &id, Value::Object(fields)));
        }
    }

    /// Figures that arrive after a turn has ended still belong to that turn.
    fn usage(&mut self, context: &Context, change: &UsageChange, writes: &mut Vec<RecordWrite>) {
        let turn_id = context.turn_id.or(self.last_turn_id.as_deref());
        let (Some(turn_id), Some(line)) = (turn_id, context.line) else {
            writes.push(self.keep_aside(context, "usage", json!(change)));
            return;
        };
        let subagent_id = self.subagents.get(&change.session_id).cloned();
        let id = self
            .usage
            .entry((turn_id.to_string(), subagent_id.clone()))
            .or_insert_with(|| line.row_id(Table::Usage));

        let mut fields = into_fields(json!({ "turn_id": turn_id, "subagent_id": subagent_id }));
        if let Some(used) = change.context_used {
            fields.insert("context_used".to_string(), json!(used));
        }
        if let Some(size) = change.context_size {
            fields.insert("context_size".to_string(), json!(size));
        }
        if let Some(tokens) = &change.tokens {
            fields.insert("tokens".to_string(), json!({ "total": tokens }));
        }
        if let Some(cost) = change.cost {
            fields.insert("cost".to_string(), json!(cost));
        }
        if !change.extra.is_empty() {
            fields.insert("extra".to_string(), shortened(&change.extra));
        }
        writes.push(row(Table::Usage, id, Value::Object(fields)));
    }

    fn request_opened(
        &mut self,
        context: &Context,
        request: &NewRequest,
        writes: &mut Vec<RecordWrite>,
    ) {
        let Some((turn_id, line)) = context.turn_and_line() else {
            return;
        };
        if let Some(tool_call) = &request.tool_call {
            self.tool_call(context, tool_call, writes);
        }
        self.finish_message(&request.session_id, writes);

        let mut extra = request.extra.clone();
        let mut tool_call = None;
        if let Some(agent_tool_id) = &request.agent_tool_id {
            let key = ToolKey {
                session_id: request.session_id.clone(),
                agent_tool_id: agent_tool_id.clone(),
            };
            tool_call = self.tool_calls.get(&key);
            if tool_call.is_none() {
                extra.insert("toolCallId".to_string(), json!(agent_tool_id));
            }
        }
        let mut fields = into_fields(json!({
            "turn_id": turn_id,
            "chat_id": self.chat_id,
            "position": self.next.thread,
            "tool_call_id": tool_call.map(|call| &call.id),
            "request_id": request.request_id,
            "subagent_id": self.subagents.get(&request.session_id),
            "options": request.options,
            "asked_at": context.at,
            "extra": shortened(&extra),
        }));
        fields.extend(match (request.kind, tool_call) {
            (RequestKind::Approval, Some(call)) => call.shown_in_approval(),
            (RequestKind::Approval, None) => Map::new(),
            (RequestKind::Question, _) => into_fields(json!({
                "message": request.message.as_deref().unwrap_or_default(),
            })),
        });
        self.next.thread += 1;
        let table = request.kind.table();
        writes.push(row(table, &line.row_id(table), Value::Object(fields)));
    }

    /// The question stands for the call that asked it, so that call gets no row.
    fn question_stands(
        &mut self,
        context: &Context,
        question: &StandingQuestion,
        writes: &mut Vec<RecordWrite>,
    ) {
        let Some((turn_id, line)) = context.turn_and_line() else {
            return;
        };
        self.finish_message(&question.session_id, writes);
        let fields = json!({
            "turn_id": turn_id,
            "chat_id": self.chat_id,
            "position": self.take_position(),
            "message": question.message,
            "options": question.form,
            "asked_at": context.at,
            "extra": { "toolCallId": question.agent_tool_id },
        });
        writes.push(row(Table::Question, &line.row_id(Table::Question), fields));
    }

    // Rows

    fn take_position(&mut self) -> i64 {
        let position = self.next.thread;
        self.next.thread += 1;
        position
    }

    fn chat_row(&self, fields: Value) -> RecordWrite {
        row(Table::Chat, &self.chat_id, fields)
    }

    fn segment_row(&self, fields: Value) -> RecordWrite {
        row(Table::Segment, &self.segment_id, fields)
    }

    fn segment_extra(&self, extra: &Map<String, Value>) -> RecordWrite {
        extra_row(Table::Segment, &self.segment_id, extra)
    }

    fn turn_or_segment_extra(&self, context: &Context, extra: &Map<String, Value>) -> RecordWrite {
        match context.turn_id {
            Some(turn_id) => extra_row(Table::Turn, turn_id, extra),
            None => self.segment_extra(extra),
        }
    }

    /// Keeps an update that has no row of its own, on the turn or else on the segment. The newest of each kind stays.
    /// It goes in a list of one, because the store merges objects and replaces lists.
    fn keep_aside(&self, context: &Context, kind: &str, update: Value) -> RecordWrite {
        let extra = into_fields(json!({ "updates": { kind: [update] } }));
        self.turn_or_segment_extra(context, &extra)
    }
}

impl ToolCallRow {
    /// Keeps what the change says. A field that is `None` was not in the line.
    fn note(&mut self, change: &ToolCallChange) {
        if let Some(kind) = &change.kind {
            self.kind.clone_from(kind);
        }
        if let Some(title) = &change.title {
            self.title.clone_from(title);
        }
        if let Some(locations) = &change.locations {
            self.locations.clone_from(locations);
        }
        if change.command.is_some() {
            self.command.clone_from(&change.command);
        }
    }

    fn shown_in_approval(&self) -> Map<String, Value> {
        // Other tools may have an input of the same name that is no command.
        let command = self.command.as_ref().filter(|_| self.kind == "execute");
        into_fields(json!({
            "kind": self.kind,
            "title": self.title,
            "command": command,
            "locations": self.locations,
        }))
    }
}

/// The first line of a text, no longer than `chat.activity` may be.
fn shortened_line(text: &str) -> String {
    let mut line = FirstLine::default();
    line.add(text);
    line.text.trim().to_string()
}

fn write_tool_content(id: &str, change: &ToolCallChange, writes: &mut Vec<RecordWrite>) {
    if let Some(text) = &change.input {
        writes.push(RecordWrite::ToolInput {
            id: id.to_string(),
            text: text.clone(),
        });
    }
    if let Some(piece) = &change.output_piece {
        writes.push(RecordWrite::AppendToolOutput {
            id: id.to_string(),
            text: piece.clone(),
        });
    } else if let Some(text) = &change.output {
        writes.push(RecordWrite::ToolOutput {
            id: id.to_string(),
            text: text.clone(),
            is_final: change.is_running() == Some(false),
        });
    }
    if let Some(diffs) = &change.diffs {
        writes.push(RecordWrite::ToolDiffs {
            id: id.to_string(),
            diffs: diffs.clone(),
        });
    }
    if !change.images.is_empty() {
        writes.push(RecordWrite::Images {
            table: Table::ToolCall,
            id: id.to_string(),
            images: change.images.clone(),
        });
    }
}

fn turn_row(context: &Context, fields: Value) -> Option<RecordWrite> {
    Some(row(Table::Turn, context.turn_id?, fields))
}

fn extra_row(table: Table, id: &str, extra: &Map<String, Value>) -> RecordWrite {
    row(table, id, json!({ "extra": shortened(extra) }))
}

fn row(table: Table, id: &str, fields: Value) -> RecordWrite {
    RecordWrite::Row(patch(table, id, fields))
}

fn patch(table: Table, id: &str, fields: Value) -> Patch {
    Patch {
        table,
        id: id.to_string(),
        fields: into_fields(fields),
    }
}

fn into_fields(value: Value) -> Map<String, Value> {
    match value {
        Value::Object(fields) => fields,
        _ => Map::new(),
    }
}

/// The fields with each long text cut to its start, followed by its full length.
fn shortened(extra: &Map<String, Value>) -> Value {
    let mut value = Value::Object(extra.clone());
    shorten_texts(&mut value);
    value
}

fn shorten_texts(value: &mut Value) {
    match value {
        Value::String(text) if text.len() > LONGEST_EXTRA_TEXT => {
            let bytes = text.len();
            text.truncate(text.floor_char_boundary(LONGEST_EXTRA_TEXT));
            text.push_str(&format!("… ({bytes} bytes)"));
        }
        Value::Array(items) => items.iter_mut().for_each(shorten_texts),
        Value::Object(fields) => fields.values_mut().for_each(shorten_texts),
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::change::Answer;
    use crate::record::TurnStatus;

    /// A recorder with a turn open, and the number of the next line.
    struct Thread {
        recorder: Recorder,
        line: i64,
        turn_id: Option<&'static str>,
    }

    impl Thread {
        fn new() -> Thread {
            let next = NextPositions { thread: 4, turn: 2 };
            let mut thread = Thread {
                recorder: Recorder::new("chat".to_string(), "seg".to_string(), next),
                line: 1,
                turn_id: Some("turn"),
            };
            thread.add(Change::TurnOpened(TurnKind::Late));
            thread
        }

        /// Records one change as its own line.
        fn add(&mut self, change: Change) -> Vec<RecordWrite> {
            let write = Write {
                turn_id: self.turn_id.map(str::to_string),
                line: Some(LinePlace {
                    segment_id: "seg".to_string(),
                    number: self.line,
                }),
                at: self.line * 100,
                changes: vec![change],
            };
            self.line += 1;
            self.recorder.record(&write)
        }
    }

    fn piece(session_id: &str, role: Role, agent_message_id: &str) -> Change {
        Change::Message(MessagePiece {
            session_id: session_id.to_string(),
            role,
            agent_message_id: Some(agent_message_id.to_string()),
            text: "text".to_string(),
            image: None,
            other_content: None,
            extra: Map::new(),
        })
    }

    fn reply() -> Change {
        piece("main", Role::Agent, "m-1")
    }

    fn tool(id: &str, starts_call: bool, status: Option<&str>) -> Change {
        Change::ToolCall(ToolCallChange {
            session_id: "main".to_string(),
            agent_tool_id: id.to_string(),
            starts_call,
            status: status.map(str::to_string),
            ..ToolCallChange::default()
        })
    }

    fn append(line: i64) -> RecordWrite {
        RecordWrite::AppendText {
            message_id: format!("seg-{line}-message"),
            text: "text".to_string(),
        }
    }

    fn finish(line: i64) -> RecordWrite {
        RecordWrite::FinishMessage {
            message_id: format!("seg-{line}-message"),
        }
    }

    fn activity(line: &str) -> RecordWrite {
        row(Table::Chat, "chat", json!({ "activity": line }))
    }

    fn fields(write: &RecordWrite) -> &Map<String, Value> {
        match write {
            RecordWrite::Row(patch) => &patch.fields,
            other => panic!("not a row: {other:?}"),
        }
    }

    #[test]
    fn pieces_that_follow_each_other_make_one_message() {
        let mut thread = Thread::new();
        let first = thread.add(reply());
        assert_eq!(fields(&first[0])["position"], 4);
        assert_eq!(first[1], append(2));
        // News of an earlier tool call does not split the message.
        thread.add(Change::Usage(UsageChange::default()));
        assert_eq!(thread.add(reply()), [append(2)]);
    }

    #[test]
    fn a_message_ends_when_something_else_follows_it() {
        for next in [
            piece("main", Role::Thought, "m-1"),
            piece("main", Role::Agent, "m-2"),
            tool("t-1", true, None),
        ] {
            let mut thread = Thread::new();
            thread.add(reply());
            let writes = thread.add(next);
            assert_eq!(writes[0], finish(2));
            assert_eq!(writes[1], activity("text"));
            assert_eq!(fields(&writes[2])["position"], 5);
            // The same reply goes on in a new row, after what came between.
            let writes = thread.add(reply());
            assert!(writes.contains(&append(4)), "{writes:?}");
        }
    }

    #[test]
    fn an_update_to_a_known_tool_call_does_not_end_the_message() {
        let mut thread = Thread::new();
        thread.add(tool("t-1", true, None));
        thread.add(reply());
        thread.add(tool("t-1", false, Some("completed")));
        assert_eq!(thread.add(reply()), [append(3)]);
    }

    #[test]
    fn a_subagent_writes_its_own_message_at_the_same_time() {
        let mut thread = Thread::new();
        thread.add(Change::Subagent(SubagentChange {
            agent_session_id: "child".to_string(),
            ..SubagentChange::default()
        }));
        thread.add(reply());
        let child = thread.add(piece("child", Role::Agent, "m-9"));
        assert_eq!(fields(&child[0])["subagent_id"], "seg-2-subagent");
        assert_eq!(thread.add(reply()), [append(3)]);
        assert_eq!(thread.add(piece("child", Role::Agent, "m-9")), [append(4)]);
        // The subagent's row is sent again once a message of it has ended.
        let next = thread.add(piece("child", Role::Agent, "m-10"));
        let again = row(Table::Subagent, "seg-2-subagent", json!({}));
        assert_eq!(next[..2], [finish(4), again]);
    }

    #[test]
    fn a_tool_call_keeps_its_row_and_its_end_follows_its_status() {
        let mut thread = Thread::new();
        let started = thread.add(tool("t-1", true, None));
        assert_eq!(fields(&started[0])["started_at"], 200);
        assert_eq!(fields(&started[0])["ended_at"], Value::Null);

        thread.turn_id = None;
        let ended = thread.add(tool("t-1", false, Some("completed")));
        assert_eq!(
            ended,
            [row(
                Table::ToolCall,
                "seg-2-tool_call",
                json!({ "status": "completed", "ended_at": 300 })
            )]
        );
        let again = thread.add(tool("t-1", false, Some("in_progress")));
        assert_eq!(fields(&again[0])["ended_at"], Value::Null);
        assert_eq!(thread.add(tool("t-1", false, None)), []);
    }

    #[test]
    fn an_id_that_is_used_again_gets_a_row_of_its_own() {
        let mut thread = Thread::new();
        thread.add(tool("t-1", true, None));
        let row_of = |writes: &[RecordWrite]| match &writes[0] {
            RecordWrite::Row(patch) => patch.id.clone(),
            other => panic!("not a row: {other:?}"),
        };
        let mut in_subagent = tool("t-1", true, None);
        if let Change::ToolCall(change) = &mut in_subagent {
            change.session_id = "child".to_string();
        }
        assert_eq!(row_of(&thread.add(in_subagent)), "seg-3-tool_call");

        // A line may say again that a call which still runs has started.
        let again = thread.add(tool("t-1", true, Some("in_progress")));
        assert_eq!(row_of(&again), "seg-2-tool_call");
        thread.add(tool("t-1", false, Some("completed")));
        let late_news = thread.add(tool("t-1", false, Some("completed")));
        assert_eq!(row_of(&late_news), "seg-2-tool_call");
        let reused = thread.add(tool("t-1", true, None));
        assert_eq!(row_of(&reused), "seg-7-tool_call");
        let ended = thread.add(tool("t-1", false, Some("completed")));
        assert_eq!(row_of(&ended), "seg-7-tool_call");
    }

    #[test]
    fn a_request_points_at_its_tool_call_or_keeps_the_agents_id() {
        let request = |agent_tool_id: &str, tool_call: Option<ToolCallChange>| {
            Change::RequestOpened(Box::new(NewRequest {
                kind: RequestKind::Question,
                session_id: "main".to_string(),
                request_id: json!(1),
                agent_tool_id: Some(agent_tool_id.to_string()),
                tool_call,
                server_call: None,
                message: Some("Which list?".to_string()),
                options: json!({}),
                extra: Map::new(),
            }))
        };
        let mut thread = Thread::new();
        thread.add(tool("t-1", true, None));
        let known = thread.add(request("t-1", None));
        assert_eq!(fields(&known[0])["tool_call_id"], "seg-2-tool_call");

        let Change::ToolCall(unsent) = tool("t-2", false, None) else {
            unreachable!();
        };
        let with_call = thread.add(request("t-2", Some(unsent)));
        assert_eq!(fields(&with_call[0])["title"], "Tool call");
        assert_eq!(fields(&with_call[1])["tool_call_id"], "seg-4-tool_call");
        assert_eq!(fields(&with_call[1])["position"], 7);

        let unknown = thread.add(request("t-3", None));
        assert_eq!(fields(&unknown[0])["tool_call_id"], Value::Null);
        assert_eq!(fields(&unknown[0])["extra"], json!({ "toolCallId": "t-3" }));
    }

    #[test]
    fn an_approval_shows_what_is_known_of_its_call() {
        let approval = Change::RequestOpened(Box::new(NewRequest {
            kind: RequestKind::Approval,
            session_id: "main".to_string(),
            request_id: json!(1),
            agent_tool_id: Some("t-1".to_string()),
            tool_call: None,
            server_call: None,
            message: None,
            options: json!([]),
            extra: Map::new(),
        }));
        for (kind, command) in [("execute", json!("sort list.txt")), ("other", Value::Null)] {
            let mut thread = Thread::new();
            thread.add(Change::ToolCall(ToolCallChange {
                session_id: "main".to_string(),
                agent_tool_id: "t-1".to_string(),
                starts_call: true,
                kind: Some(kind.to_string()),
                title: Some("Sort the list".to_string()),
                command: Some("sort list.txt".to_string()),
                ..ToolCallChange::default()
            }));
            // The newest news of the call counts.
            thread.add(Change::ToolCall(ToolCallChange {
                session_id: "main".to_string(),
                agent_tool_id: "t-1".to_string(),
                locations: Some(vec!["/work/list.txt".to_string()]),
                ..ToolCallChange::default()
            }));
            let writes = thread.add(approval.clone());
            let shown = fields(&writes[0]);
            assert_eq!(shown["title"], "Sort the list");
            assert_eq!(shown["command"], command);
            assert_eq!(shown["locations"], json!(["/work/list.txt"]));
        }
    }

    #[test]
    fn the_activity_is_the_first_line_that_says_something() {
        let mut thread = Thread::new();
        for text in ["\n  \nThe list", " is sorted.\n", "Two rows moved."] {
            let mut change = reply();
            if let Change::Message(piece) = &mut change {
                piece.text = text.to_string();
            }
            thread.add(change);
        }
        let ended = thread.add(tool("t-1", true, None));
        assert_eq!(ended[1], activity("The list is sorted."));
        assert_eq!(ended.last(), Some(&activity("Tool call")));

        let long = "é".repeat(LONGEST_ACTIVITY);
        let Change::ToolCall(mut named) = tool("t-2", true, None) else {
            unreachable!();
        };
        named.title = Some(long);
        let writes = thread.add(Change::ToolCall(named));
        let expected = "é".repeat(LONGEST_ACTIVITY / 2);
        assert_eq!(writes.last(), Some(&activity(&expected)));
    }

    #[test]
    fn usage_after_a_turn_goes_on_that_turns_row() {
        let mut thread = Thread::new();
        let usage = |used: i64| {
            Change::Usage(UsageChange {
                context_used: Some(used),
                ..UsageChange::default()
            })
        };
        thread.add(usage(1));
        thread.turn_id = None;
        let after = thread.add(usage(2));
        assert_eq!(
            after,
            [row(
                Table::Usage,
                "seg-2-usage",
                json!({ "turn_id": "turn", "subagent_id": null, "context_used": 2 })
            )]
        );
    }

    #[test]
    fn news_with_no_turn_and_no_row_is_kept_on_the_segment() {
        let mut thread = Thread::new();
        thread.turn_id = None;
        for change in [
            reply(),
            tool("t-9", false, None),
            Change::Plan(json!([])),
            Change::Unknown {
                kind: "made_up".to_string(),
                fields: Map::new(),
            },
        ] {
            let writes = thread.add(change);
            let [RecordWrite::Row(patch)] = writes.as_slice() else {
                panic!("not one row: {writes:?}");
            };
            assert_eq!(patch.table, Table::Segment);
            let updates = patch.fields["extra"]["updates"].as_object().unwrap();
            // The store merges an object into the one before it, and it replaces a list.
            assert!(updates.values().all(Value::is_array), "{updates:?}");
        }
    }

    #[test]
    fn the_end_of_a_turn_finishes_its_messages() {
        let mut thread = Thread::new();
        thread.add(reply());
        let writes = thread.add(Change::TurnClosed(TurnClose {
            status: TurnStatus::Ended,
            stop_reason: None,
            error: None,
            cancel_step: None,
        }));
        assert_eq!(writes[0], finish(2));
        assert_eq!(fields(&writes[2])["status"], "ended");
        assert_eq!(fields(&writes[2])["stalled"], false);
    }

    #[test]
    fn a_long_text_with_no_column_is_cut() {
        let long = "é".repeat(5000);
        let extra = json!({ "short": "a", "list": [{ "long": long }] });
        let cut = shortened(extra.as_object().unwrap());
        assert_eq!(cut["short"], "a");
        let text = cut["list"][0]["long"].as_str().unwrap();
        assert!(text.len() < 4200);
        assert!(text.ends_with("é… (10000 bytes)"), "{text}");
    }

    #[test]
    fn an_answer_is_kept_and_sent_in_its_own_form() {
        let chosen = Answer::Chosen {
            option_id: "yes".to_string(),
        };
        let filled = Answer::Filled {
            values: into_fields(json!({ "colour": "Blue" })),
        };
        let approval = RequestKind::Approval;
        let question = RequestKind::Question;
        for (answer, kind, column, reply) in [
            (
                chosen,
                approval,
                json!("yes"),
                json!({ "outcome": { "outcome": "selected", "optionId": "yes" } }),
            ),
            (
                filled,
                question,
                json!({ "action": "accept", "content": { "colour": "Blue" } }),
                json!({ "action": "accept", "content": { "colour": "Blue" } }),
            ),
            (
                Answer::Cancelled,
                approval,
                json!("cancelled"),
                json!({ "outcome": { "outcome": "cancelled" } }),
            ),
            (
                Answer::Cancelled,
                question,
                json!("cancelled"),
                json!({ "action": "cancel" }),
            ),
        ] {
            assert_eq!(answer.to_column(), column);
            assert_eq!(answer.to_reply(kind), reply);
        }
    }
}
