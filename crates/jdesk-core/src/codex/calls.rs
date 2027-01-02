//! Completes what Codex says about its tool calls.
//!
//! - What a command prints comes in pieces, in a `_meta` field of the adapter's own.
//! - A call that the user refuses gets no update. Its turn ends as `cancelled`.

use std::collections::{BTreeSet, HashMap};

use serde_json::{Map, Value};

use crate::agent::Translated;
use crate::change::{Change, NewRequest, PromptEnd, ToolCallChange, ToolKey};
use crate::line::{RawLine, SentRequests};
use crate::subagents::{SubagentSessions, is_new_process};

/// The tool calls of one agent process.
#[derive(Debug, Default)]
pub struct Calls {
    subagents: SubagentSessions,
    /// What each running command has printed.
    printed: HashMap<ToolKey, String>,
    /// The calls that asked for approval and have had no update since.
    asked: BTreeSet<ToolKey>,
}

impl Calls {
    pub fn translate(&mut self, line: &RawLine, sent: &SentRequests) -> Translated {
        if is_new_process(line, sent) {
            *self = Calls::default();
        }
        match self.subagents.translate(line, sent) {
            Translated::Update(mut changes) => {
                for change in &mut changes {
                    if let Change::ToolCall(call) = change {
                        self.asked.remove(&call.key());
                        let raw_output = &line.message["params"]["update"]["rawOutput"];
                        self.add_printed_text(call, raw_output);
                    }
                }
                Translated::Update(changes)
            }
            Translated::Request(request) => {
                self.note_request(&request);
                Translated::Request(request)
            }
            Translated::PromptEnded { mut changes, end } => {
                changes.extend(self.end_refused_calls(&end));
                Translated::PromptEnded { changes, end }
            }
            other @ (Translated::Nothing | Translated::MessageAnswered { .. }) => other,
        }
    }

    /// Gives the call what its command has printed so far. Output that came as content is whole already, and stays.
    fn add_printed_text(&mut self, call: &mut ToolCallChange, raw_output: &Value) {
        let key = call.key();
        let has_ended = call.is_running() == Some(false);
        if let Some(piece) = take_printed_piece(&mut call.extra) {
            self.printed
                .entry(key.clone())
                .or_default()
                .push_str(&piece);
            if !has_ended && !piece.is_empty() {
                call.output_piece = Some(piece);
            }
        }
        if !has_ended {
            return;
        }
        let Some(text) = self.printed.remove(&key) else {
            return;
        };

        // The raw output of a command holds only its exit code.
        let is_raw = call.output.is_some() && !call.extra.contains_key("rawOutput");
        if call.output.is_none() || is_raw {
            call.output = Some(text);
            if is_raw {
                call.extra
                    .insert("rawOutput".to_string(), raw_output.clone());
            }
        }
    }

    fn note_request(&mut self, request: &NewRequest) {
        if let Some(call) = &request.tool_call {
            self.asked.insert(call.key());
        }
    }

    /// Ends each call that still waits for the user when a turn ends as `cancelled`.
    fn end_refused_calls(&mut self, end: &PromptEnd) -> Vec<Change> {
        let asked = std::mem::take(&mut self.asked);
        if end.stop_reason.as_deref() != Some("cancelled") {
            return Vec::new();
        }
        asked
            .into_iter()
            .map(|key| {
                Change::ToolCall(ToolCallChange {
                    session_id: key.session_id,
                    agent_tool_id: key.agent_tool_id,
                    status: Some("cancelled".to_string()),
                    ..ToolCallChange::default()
                })
            })
            .collect()
    }
}

/// Takes the newest piece of a command's printed text out of the fields that have no column.
fn take_printed_piece(extra: &mut Map<String, Value>) -> Option<String> {
    let meta = extra.get_mut("_meta")?.as_object_mut()?;
    let piece = meta.get("terminal_output_delta")?["data"]
        .as_str()?
        .to_string();
    meta.remove("terminal_output_delta");
    if meta.is_empty() {
        extra.remove("_meta");
    }
    Some(piece)
}
