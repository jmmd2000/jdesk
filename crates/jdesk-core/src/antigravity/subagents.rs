//! Puts what Antigravity says about its subagents in the standard's terms.
//!
//! A subagent has no session of its own here. Its tool calls arrive in the chat's session, and each of their IDs starts
//! with the subagent's ID, as in `<subagent>:<call>`. That ID stands in for the session ID. Nothing tells when a
//! subagent is done, so it counts as done when the turn ends. What a subagent says is not sent.

use std::collections::BTreeMap;

use serde_json::Value;

use crate::agent::Translated;
use crate::change::{Change, NewRequest, SubagentChange, ToolCallChange};
use crate::line::{RawLine, SentRequests};
use crate::subagents::is_new_process;
use crate::translate::translate_standard;

/// The tool that starts a subagent.
const LAUNCH_TOOL: &str = "invoke_subagent";

/// The subagents of one agent process.
#[derive(Debug, Default)]
pub struct Subagents {
    /// Whether each subagent is running, by its ID.
    running: BTreeMap<String, bool>,
    /// The launches of this turn whose subagent has not been heard of, by the ID of the call.
    launches: BTreeMap<String, Launch>,
}

/// What the call that starts a subagent says of it.
#[derive(Debug, Default)]
struct Launch {
    /// The ID of the call.
    call: Option<String>,
    title: Option<String>,
    kind: Option<String>,
}

impl Subagents {
    pub fn translate(&mut self, line: &RawLine, sent: &SentRequests) -> Translated {
        if is_new_process(line, sent) {
            *self = Subagents::default();
        }
        match translate_standard(line, sent) {
            Translated::Update(changes) => {
                let changes = changes
                    .into_iter()
                    .flat_map(|change| self.place(change))
                    .collect();
                Translated::Update(changes)
            }
            Translated::Request(mut request) => {
                place_request(&mut request);
                Translated::Request(request)
            }
            Translated::PromptEnded { mut changes, end } => {
                changes.extend(self.end_all());
                Translated::PromptEnded { changes, end }
            }
            Translated::Nothing => Translated::Nothing,
        }
    }

    fn place(&mut self, change: Change) -> Vec<Change> {
        let Change::ToolCall(mut call) = change else {
            return vec![change];
        };
        let Some(subagent_id) = subagent_of(&call.agent_tool_id).map(str::to_string) else {
            self.note_launch(&call);
            return vec![Change::ToolCall(call)];
        };
        let news = self.note_call(&subagent_id, call.starts_call);
        call.session_id = subagent_id;
        news.into_iter().chain([Change::ToolCall(call)]).collect()
    }

    /// Gives the subagent's row when it is new, and marks it as running when it starts to work again.
    fn note_call(&mut self, subagent_id: &str, starts_call: bool) -> Option<Change> {
        let launch = match self.running.get(subagent_id) {
            None => self.take_launch(),
            Some(false) if starts_call => Launch::default(),
            Some(_) => return None,
        };
        self.running.insert(subagent_id.to_string(), true);
        Some(Change::Subagent(SubagentChange {
            agent_session_id: subagent_id.to_string(),
            agent_tool_id: launch.call,
            title: launch.title,
            kind: launch.kind,
            state: Some("running".to_string()),
            ..SubagentChange::default()
        }))
    }

    /// Nothing joins a subagent to the call that started it, so with several to choose from it gets no title.
    fn take_launch(&mut self) -> Launch {
        if self.launches.len() > 1 {
            return Launch::default();
        }
        self.launches
            .pop_first()
            .map(|(_, launch)| launch)
            .unwrap_or_default()
    }

    fn note_launch(&mut self, call: &ToolCallChange) {
        if call.extra.get("name").and_then(Value::as_str) != Some(LAUNCH_TOOL) {
            return;
        }
        if matches!(call.status.as_deref(), Some("failed" | "cancelled")) {
            self.launches.remove(&call.agent_tool_id);
            return;
        }
        // The later lines of a call repeat its input, and its subagent may have taken the launch by then.
        if !call.starts_call {
            return;
        }
        let input: Value = call
            .input
            .as_deref()
            .and_then(|input| serde_json::from_str(input).ok())
            .unwrap_or_default();
        let launch = Launch {
            call: Some(call.agent_tool_id.clone()),
            title: input["Role"].as_str().map(str::to_string),
            kind: input["TypeName"].as_str().map(str::to_string),
        };
        self.launches.insert(call.agent_tool_id.clone(), launch);
    }

    fn end_all(&mut self) -> Vec<Change> {
        self.launches.clear();
        let mut changes = Vec::new();
        for (subagent_id, is_running) in &mut self.running {
            if *is_running {
                *is_running = false;
                changes.push(Change::Subagent(SubagentChange {
                    agent_session_id: subagent_id.clone(),
                    state: Some("idle".to_string()),
                    ..SubagentChange::default()
                }));
            }
        }
        changes
    }
}

fn place_request(request: &mut NewRequest) {
    let Some(subagent_id) = request.agent_tool_id.as_deref().and_then(subagent_of) else {
        return;
    };
    let subagent_id = subagent_id.to_string();
    if let Some(call) = &mut request.tool_call {
        call.session_id = subagent_id.clone();
    }
    request.session_id = subagent_id;
}

/// The ID of the subagent that made a call. `None` for a call of the chat's own agent.
///
/// Only a prefix in the form of a UUID counts, so that a colon in another kind of ID makes no subagent.
fn subagent_of(tool_call_id: &str) -> Option<&str> {
    let (prefix, _) = tool_call_id.split_once(':')?;
    is_uuid(prefix).then_some(prefix)
}

fn is_uuid(text: &str) -> bool {
    let lengths: Vec<usize> = text.split('-').map(str::len).collect();
    lengths == [8, 4, 4, 4, 12]
        && text
            .chars()
            .all(|character| character == '-' || character.is_ascii_hexdigit())
}
