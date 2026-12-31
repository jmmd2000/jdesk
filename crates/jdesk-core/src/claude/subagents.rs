//! Puts what Claude says about its subagents in the standard's terms.
//!
//! Claude reports a subagent in one of two ways:
//!
//! - As a session of its own, when the helper declares `subagents`.
//! - Inside its parent's session. The parent makes a call to the tool `Agent`, and each call of the subagent names
//!   that call. The ID of the `Agent` call then stands in for the session ID the subagent does not have.

use std::collections::HashMap;

use serde_json::Value;

use crate::agent::Translated;
use crate::change::{Change, NewRequest, SubagentChange, ToolCallChange};
use crate::line::{RawLine, SentRequests};
use crate::subagents::{SubagentSessions, is_new_process};

/// The subagents of one agent process.
#[derive(Debug, Default)]
pub struct Subagents {
    sessions: SubagentSessions,
    /// The calls to the tool `Agent`, by their ID.
    launches: HashMap<String, Launch>,
    /// The ID of the `Agent` call behind each call of a subagent that has no session, by the ID of the subagent's call.
    launch_of_call: HashMap<String, String>,
}

/// What a call to the tool `Agent` says of the subagent it starts.
#[derive(Debug, Default)]
struct Launch {
    title: Option<String>,
    kind: Option<String>,
    is_announced: bool,
}

impl Subagents {
    pub fn translate(&mut self, line: &RawLine, sent: &SentRequests) -> Translated {
        if is_new_process(line, sent) {
            *self = Subagents::default();
        }
        match self.sessions.translate(line, sent) {
            Translated::Update(changes) => {
                let changes = changes
                    .into_iter()
                    .flat_map(|change| self.place(change))
                    .collect();
                Translated::Update(changes)
            }
            Translated::Request(mut request) => {
                self.place_request(&mut request);
                Translated::Request(request)
            }
            other => other,
        }
    }

    fn place(&mut self, change: Change) -> Vec<Change> {
        match change {
            Change::ToolCall(call) if !self.sessions.contains(&call.session_id) => {
                self.place_tool_call(call)
            }
            change => vec![change],
        }
    }

    /// Places a call that came in the parent's session. It may be a subagent's.
    fn place_tool_call(&mut self, mut call: ToolCallChange) -> Vec<Change> {
        let facts = &call.extra.get("_meta").unwrap_or(&Value::Null)["claudeCode"];
        if let Some(launch_id) = facts["parentToolUseId"].as_str() {
            self.launch_of_call
                .insert(call.agent_tool_id.clone(), launch_id.to_string());
        }
        // The tool was named `Task` before it was named `Agent`.
        if matches!(facts["toolName"].as_str(), Some("Agent" | "Task")) {
            self.note_launch(&call);
        }

        let mut changes = Vec::new();
        if let Some(launch_id) = self.launch_of_call.get(&call.agent_tool_id) {
            let launch = self.launches.entry(launch_id.clone()).or_default();
            changes.extend(launch.announce(launch_id));
            call.session_id = launch_id.clone();
        }
        let own_id = call.agent_tool_id.clone();
        let ends_subagent = call.is_running() == Some(false)
            && self
                .launches
                .get(&own_id)
                .is_some_and(|launch| launch.is_announced);
        changes.push(Change::ToolCall(call));
        if ends_subagent {
            changes.push(Change::Subagent(SubagentChange {
                agent_session_id: own_id,
                state: Some("idle".to_string()),
                ..SubagentChange::default()
            }));
        }
        changes
    }

    /// The input of a call arrives in pieces, and each piece holds all that came before.
    fn note_launch(&mut self, call: &ToolCallChange) {
        let launch = self.launches.entry(call.agent_tool_id.clone()).or_default();
        let input: Value = call
            .input
            .as_deref()
            .and_then(|input| serde_json::from_str(input).ok())
            .unwrap_or_default();
        if let Some(title) = input["description"].as_str() {
            launch.title = Some(title.to_string());
        }
        if let Some(kind) = input["subagent_type"].as_str() {
            launch.kind = Some(kind.to_string());
        }
    }

    /// A request about a subagent's call names the parent's session when the subagent has none.
    fn place_request(&self, request: &mut NewRequest) {
        let Some(agent_tool_id) = &request.agent_tool_id else {
            return;
        };
        let Some(launch_id) = self.launch_of_call.get(agent_tool_id) else {
            return;
        };
        request.session_id = launch_id.clone();
        if let Some(call) = &mut request.tool_call {
            call.session_id = launch_id.clone();
        }
    }
}

impl Launch {
    /// The subagent's row, the first time it is asked for. A call to `Agent` that starts nothing gets none.
    fn announce(&mut self, launch_id: &str) -> Option<Change> {
        if self.is_announced {
            return None;
        }
        self.is_announced = true;
        Some(Change::Subagent(SubagentChange {
            agent_session_id: launch_id.to_string(),
            agent_tool_id: Some(launch_id.to_string()),
            title: self.title.clone(),
            kind: self.kind.clone(),
            state: Some("running".to_string()),
            ..SubagentChange::default()
        }))
    }
}
