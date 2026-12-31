//! Sessions that an agent has and jdesk did not start: what a list says of one, and how its history becomes rows.

use std::collections::BTreeSet;
use std::sync::Arc;

use serde_json::Value;
use time::OffsetDateTime;
use time::format_description::well_known::Rfc3339;

use crate::agent::{Agent, Translated};
use crate::change::{Change, MessagePiece, RecordWrite, ToolKey, TurnClose, Write};
use crate::line::{LinePlace, RawLine, SentRequests};
use crate::record::{Role, Table, TurnKind, TurnStatus};
use crate::recorder::{EarlierRows, Recorder};

/// A session as `session/list` gives it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ListedSession {
    pub session_id: String,
    pub folder: String,
    pub title: Option<String>,
    /// When it last changed, in UTC milliseconds. Zero when the agent does not say.
    pub updated_at: i64,
}

impl ListedSession {
    /// `None` for an item that names no session or no folder.
    pub fn read(item: &Value) -> Option<ListedSession> {
        let updated_at = item["updatedAt"].as_str().and_then(milliseconds);
        Some(ListedSession {
            session_id: item["sessionId"].as_str()?.to_string(),
            folder: item["cwd"].as_str()?.to_string(),
            title: item["title"].as_str().map(str::to_string),
            updated_at: updated_at.unwrap_or_default(),
        })
    }
}

fn milliseconds(time: &str) -> Option<i64> {
    let time = OffsetDateTime::parse(time, &Rfc3339).ok()?;
    i64::try_from(time.unix_timestamp_nanos() / 1_000_000).ok()
}

/// Whether the agent can give a session's history without opening it, by its reply to `initialize`.
pub fn can_read_sessions(initialized: &Value) -> bool {
    initialized["_meta"]["sessionRead"]["supported"] == true
}

/// Whether a line of a session's history is text that the user or the main agent said, or the session's title.
pub fn is_said_in(message: &Value, session_id: &str) -> bool {
    let params = &message["params"];
    let update = &params["update"];
    let is_text = || update["content"]["type"] == "text";
    match update["sessionUpdate"].as_str() {
        Some("user_message_chunk" | "agent_message_chunk") => {
            params["sessionId"] == session_id && is_text()
        }
        Some("session_info_update") => params["sessionId"] == session_id,
        _ => false,
    }
}

/// Whether `folder` is `parent` or is inside it.
pub fn is_inside(folder: &str, parent: &str) -> bool {
    folder
        .strip_prefix(parent.trim_end_matches('/'))
        .is_some_and(|rest| rest.is_empty() || rest.starts_with('/'))
}

/// Turns the `session/update` lines of a history into writes to the rows of one segment.
///
/// A history says nothing of when a turn started or how it ended. So a turn starts with each prompt, and every turn has the
/// time that the reader is given.
pub struct HistoryReader {
    agent: Arc<dyn Agent>,
    recorder: Recorder,
    segment_id: String,
    /// The session that is read. A line of another one is about a subagent.
    session_id: String,
    next_line: i64,
    turn_id: Option<String>,
    is_turn_open: bool,
    /// The agent's ID of the prompt that is being read. It may come in more than one piece.
    prompt: Option<Option<String>>,
    running_calls: BTreeSet<ToolKey>,
    starts_with_prompt: Option<bool>,
}

/// The place in a segment that a history goes on from.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct HistoryPlace {
    pub next_line: i64,
    pub earlier: EarlierRows,
}

impl HistoryReader {
    /// The agent must have heard nothing yet.
    pub fn new(
        agent: Arc<dyn Agent>,
        recorder: Recorder,
        segment_id: String,
        session_id: String,
        place: HistoryPlace,
    ) -> HistoryReader {
        let calls = place.earlier.tool_calls.iter();
        HistoryReader {
            agent,
            segment_id,
            session_id,
            next_line: place.next_line,
            turn_id: place.earlier.turn_id.clone(),
            is_turn_open: false,
            prompt: None,
            running_calls: calls.map(|(key, _)| key.clone()).collect(),
            starts_with_prompt: None,
            recorder: recorder.with_earlier(place.earlier),
        }
    }

    /// Takes one line. `at` is in UTC milliseconds.
    pub fn read(&mut self, text: &str, at: i64) -> Vec<RecordWrite> {
        let place = LinePlace {
            segment_id: self.segment_id.clone(),
            number: self.next_line,
        };
        self.next_line += 1;
        let line = RawLine::new(place, text);
        let Translated::Update(changes) = self.agent.translate(&line, &SentRequests::default())
        else {
            return Vec::new();
        };
        let changes: Vec<Change> = changes.into_iter().filter(is_kept).collect();

        let mut writes = Vec::new();
        if let Some(prompt) = changes.iter().find_map(|change| self.prompt_in(change)) {
            if self.prompt.as_ref() != Some(&prompt) {
                self.starts_with_prompt.get_or_insert(true);
                self.close_turn(at, &mut writes);
                self.open_turn(TurnKind::Prompt, &line.place, at, &mut writes);
            }
            self.prompt = Some(prompt);
        } else if changes.iter().any(is_said) {
            self.prompt = None;
            self.starts_with_prompt.get_or_insert(false);
            if self.turn_id.is_none() {
                self.open_turn(TurnKind::Late, &line.place, at, &mut writes);
            }
            self.is_turn_open = true;
        }
        for change in &changes {
            self.note_call(change);
        }
        if !changes.is_empty() {
            writes.extend(self.record(changes, Some(line.place), at));
        }
        writes
    }

    /// Ends the last turn. Its tool calls may still run, so they are left as they are.
    pub fn finish(&mut self, at: i64) -> Vec<RecordWrite> {
        let mut writes = Vec::new();
        self.end_turn(at, &mut writes);
        writes
    }

    pub fn next_line(&self) -> i64 {
        self.next_line
    }

    /// Whether what was read first is not a prompt. The start of the chat is missing then.
    pub fn starts_part_way(&self) -> bool {
        self.starts_with_prompt == Some(false)
    }

    /// The agent's ID of the prompt that the change is a piece of.
    fn prompt_in(&self, change: &Change) -> Option<Option<String>> {
        match change {
            Change::Message(MessagePiece {
                session_id,
                role: Role::User,
                agent_message_id,
                ..
            }) if *session_id == self.session_id => Some(agent_message_id.clone()),
            _ => None,
        }
    }

    fn open_turn(
        &mut self,
        kind: TurnKind,
        place: &LinePlace,
        at: i64,
        writes: &mut Vec<RecordWrite>,
    ) {
        self.turn_id = Some(place.row_id(Table::Turn));
        self.is_turn_open = true;
        writes.extend(self.record(vec![Change::PastTurnOpened(kind)], None, at));
    }

    /// Another prompt follows, so nothing of the turn runs any more.
    fn close_turn(&mut self, at: i64, writes: &mut Vec<RecordWrite>) {
        let left = std::mem::take(&mut self.running_calls);
        if !left.is_empty() {
            let cancelled = left.into_iter().map(Change::ToolCallCancelled).collect();
            writes.extend(self.record(cancelled, None, at));
        }
        self.end_turn(at, writes);
    }

    fn end_turn(&mut self, at: i64, writes: &mut Vec<RecordWrite>) {
        if !self.is_turn_open {
            return;
        }
        self.is_turn_open = false;
        let close = TurnClose {
            status: TurnStatus::Ended,
            stop_reason: None,
            error: None,
            cancel_step: None,
        };
        writes.extend(self.record(vec![Change::TurnClosed(close)], None, at));
    }

    fn note_call(&mut self, change: &Change) {
        if let Change::ToolCall(call) = change {
            match call.is_running() {
                Some(true) => self.running_calls.insert(call.key()),
                Some(false) => self.running_calls.remove(&call.key()),
                None => false,
            };
        }
    }

    fn record(
        &mut self,
        changes: Vec<Change>,
        line: Option<LinePlace>,
        at: i64,
    ) -> Vec<RecordWrite> {
        self.recorder.record(&Write {
            turn_id: self.turn_id.clone(),
            line,
            at,
            changes,
        })
    }
}

/// A cursor is for the next read. What the session lets a user choose is for the program that runs it.
fn is_kept(change: &Change) -> bool {
    match change {
        Change::Unknown { kind, .. } => kind != "cursor_update",
        Change::Options(_) | Change::Chosen(_) | Change::Commands(_) => false,
        _ => true,
    }
}

/// Whether the change is a part of the chat's thread.
fn is_said(change: &Change) -> bool {
    matches!(
        change,
        Change::Message(_) | Change::ToolCall(_) | Change::Subagent(_)
    )
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use serde_json::json;

    use super::*;
    use crate::agent::AgentCommand;
    use crate::claude::ClaudeAgent;
    use crate::recorder::NextPositions;
    use crate::testing::update_line;

    fn reader(place: HistoryPlace) -> HistoryReader {
        let next = NextPositions { thread: 1, turn: 1 };
        let recorder = Recorder::new("chat".to_string(), "segment".to_string(), next);
        let agent = Arc::new(ClaudeAgent::new(AgentCommand {
            program: String::new(),
            arguments: Vec::new(),
            environment: BTreeMap::new(),
        }));
        let session = "main".to_string();
        HistoryReader::new(agent, recorder, "segment".to_string(), session, place)
    }

    fn line(session: &str, update: Value) -> String {
        update_line(session, update).to_string()
    }

    fn message(kind: &str, id: &str, text: &str) -> Value {
        json!({ "sessionUpdate": kind, "messageId": id, "content": { "type": "text", "text": text } })
    }

    fn tool_call(kind: &str, status: &str) -> Value {
        json!({ "sessionUpdate": kind, "toolCallId": "call", "title": "Count", "status": status })
    }

    /// The table, the ID and the named columns of each row that was written, in order.
    fn rows(writes: &[RecordWrite], columns: &[&str]) -> Vec<(Table, String, Vec<Value>)> {
        writes
            .iter()
            .filter_map(|write| match write {
                RecordWrite::Row(patch) if patch.table != Table::Chat => Some((
                    patch.table,
                    patch.id.clone(),
                    columns
                        .iter()
                        .filter_map(|column| patch.fields.get(*column).cloned())
                        .collect(),
                )),
                _ => None,
            })
            .collect()
    }

    fn turns(writes: &[RecordWrite]) -> Vec<(String, Vec<Value>)> {
        rows(writes, &["kind", "status"])
            .into_iter()
            .filter(|(table, ..)| *table == Table::Turn)
            .map(|(_, id, values)| (id, values))
            .collect()
    }

    #[test]
    fn each_prompt_starts_a_turn_also_when_it_comes_in_pieces() {
        let mut reader = reader(HistoryPlace::default());
        let mut writes = Vec::new();
        for update in [
            message("user_message_chunk", "one", "Count "),
            message("user_message_chunk", "one", "the jars."),
            tool_call("tool_call", "pending"),
            message("agent_message_chunk", "a", "Forty."),
            json!({ "sessionUpdate": "cursor_update", "cursorId": "c" }),
            message("user_message_chunk", "two", "And the lids?"),
        ] {
            writes.extend(reader.read(&line("main", update), 5));
        }
        writes.extend(reader.finish(5));

        assert_eq!(
            turns(&writes),
            [
                (
                    "segment-0-turn".to_string(),
                    vec![json!("prompt"), json!("running")]
                ),
                ("segment-0-turn".to_string(), vec![json!("ended")]),
                (
                    "segment-5-turn".to_string(),
                    vec![json!("prompt"), json!("running")]
                ),
                ("segment-5-turn".to_string(), vec![json!("ended")]),
            ]
        );
        // The call that nobody ended ends with its turn.
        let cancelled = rows(&writes, &["status"]);
        assert!(cancelled.contains(&(
            Table::ToolCall,
            "segment-2-tool_call".to_string(),
            vec![json!("cancelled")]
        )));
        assert!(!reader.starts_part_way());
        assert_eq!(reader.next_line(), 6);
    }

    #[test]
    fn a_history_that_starts_with_an_answer_starts_part_way() {
        let mut reader = reader(HistoryPlace::default());
        let writes = reader.read(
            &line("main", message("agent_message_chunk", "a", "Forty.")),
            5,
        );
        assert_eq!(
            turns(&writes),
            [(
                "segment-0-turn".to_string(),
                vec![json!("late"), json!("running")]
            )]
        );
        assert!(reader.starts_part_way());
    }

    #[test]
    fn a_later_read_goes_on_with_the_last_turn_and_the_call_that_ran() {
        let key = ToolKey {
            session_id: "main".to_string(),
            agent_tool_id: "call".to_string(),
        };
        let place = HistoryPlace {
            next_line: 9,
            earlier: EarlierRows {
                turn_id: Some("turn".to_string()),
                tool_calls: vec![(key, "row".to_string())],
                subagents: vec![("child".to_string(), "helper".to_string())],
            },
        };
        let mut reader = reader(place);
        let mut writes = Vec::new();
        for (session, update) in [
            ("main", tool_call("tool_call_update", "completed")),
            (
                "child",
                message("user_message_chunk", "x", "Look in the cellar."),
            ),
            ("main", message("agent_message_chunk", "a", "Forty.")),
        ] {
            writes.extend(reader.read(&line(session, update), 5));
        }
        writes.extend(reader.finish(5));

        assert_eq!(turns(&writes), [("turn".to_string(), vec![json!("ended")])]);
        let messages: Vec<Vec<Value>> = rows(&writes, &["turn_id", "role", "subagent_id"])
            .into_iter()
            .filter(|(table, ..)| *table == Table::Message)
            .map(|(.., values)| values)
            .collect();
        assert_eq!(
            messages,
            [
                [json!("turn"), json!("user"), json!("helper")],
                [json!("turn"), json!("agent"), json!(null)],
            ]
        );
        let calls = rows(&writes, &["status", "ended_at"]);
        assert!(calls.contains(&(
            Table::ToolCall,
            "row".to_string(),
            vec![json!("completed"), json!(5)]
        )));
    }

    #[test]
    fn a_listed_session_has_its_time_in_milliseconds() {
        let item = json!({ "sessionId": "s", "cwd": "/work", "title": null, "updatedAt": "2026-12-31T00:00:01.250Z" });
        let session = ListedSession::read(&item).unwrap();
        assert_eq!(session.updated_at, 1_798_675_201_250);
        assert_eq!(session.title, None);
        assert_eq!(ListedSession::read(&json!({ "sessionId": "s" })), None);
    }

    #[test]
    fn a_folder_is_inside_itself_and_not_inside_one_whose_name_it_starts_with() {
        assert!(is_inside("/work/scratch", "/work/scratch/"));
        assert!(is_inside("/work/scratch/a", "/work/scratch"));
        assert!(!is_inside("/work/scratch-two", "/work/scratch"));
    }
}
