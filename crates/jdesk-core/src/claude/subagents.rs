//! Puts what Claude says about its subagents in the standard's terms.
//!
//! Claude reports a subagent in one of two ways:
//!
//! - As a session of its own, when the helper declares `subagents`. A `subagent_update` announces it, its updates come
//!   under its session ID, and a `session_message` carries its prompt down and its answer back.
//! - Inside its parent's session. The parent makes a call to the tool `Agent`, and each call of the subagent names
//!   that call. The ID of the `Agent` call then stands in for the session ID the subagent does not have.

use std::collections::{HashMap, HashSet};

use serde_json::{Map, Value, json};

use crate::agent::Translated;
use crate::change::{Change, NewRequest, SubagentChange, ToolCallChange};
use crate::line::{RawLine, SentRequests};
use crate::translate::translate_standard;

/// The subagents of one agent process.
#[derive(Debug, Default)]
pub struct Subagents {
    /// The session IDs of the subagents that have a session of their own.
    sessions: HashSet<String>,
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
        if sent.method(&line.message["id"]) == Some("initialize") {
            // A new process announces its subagents again.
            *self = Subagents::default();
        }
        if let Some(translated) = self.read_session_message(line, sent) {
            return translated;
        }
        let session_id = line.message["params"]["sessionId"]
            .as_str()
            .unwrap_or_default();
        match translate_standard(line, sent) {
            Translated::Update(changes) => {
                let changes = changes
                    .into_iter()
                    .flat_map(|change| self.place(change, session_id))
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

    /// Reads a message between a subagent and its parent as a message in the subagent's session: its prompt as the
    /// user's, and its answer as its own. `None` when the line is something else, or names no known subagent.
    ///
    /// Claude sends the same message to both sessions. The copy in the parent's session says nothing.
    fn read_session_message(&self, line: &RawLine, sent: &SentRequests) -> Option<Translated> {
        let params = &line.message["params"];
        let update = &params["update"];
        if update["sessionUpdate"] != "session_message" {
            return None;
        }
        let blocks = update["content"].as_array()?;
        let (subagent, kind) = if self.is_subagent(&update["recipientSessionId"]) {
            (&update["recipientSessionId"], "user_message_chunk")
        } else if self.is_subagent(&update["senderSessionId"]) {
            (&update["senderSessionId"], "agent_message_chunk")
        } else {
            return None;
        };
        if params["sessionId"] != *subagent {
            return Some(Translated::Nothing);
        }

        let mut changes = Vec::new();
        for block in blocks {
            let mut piece = line.clone();
            let fields = &mut piece.message["params"]["update"];
            fields["sessionUpdate"] = json!(kind);
            fields["content"] = block.clone();
            if let Translated::Update(read) = translate_standard(&piece, sent) {
                changes.extend(read);
            }
        }
        Some(Translated::Update(changes))
    }

    fn is_subagent(&self, session_id: &Value) -> bool {
        session_id
            .as_str()
            .is_some_and(|session_id| self.sessions.contains(session_id))
    }

    /// Gives a change to the subagent it belongs to. `session_id` is the session that the line names.
    fn place(&mut self, change: Change, session_id: &str) -> Vec<Change> {
        let in_subagent = self.sessions.contains(session_id);
        match change {
            Change::Subagent(mut subagent) => {
                self.sessions.insert(subagent.agent_session_id.clone());
                if in_subagent {
                    let parent = json!(session_id);
                    subagent.extra.insert("parentSessionId".to_string(), parent);
                }
                vec![Change::Subagent(subagent)]
            }
            Change::ToolCall(call) if !in_subagent => self.place_tool_call(call),
            change if in_subagent => vec![keep_on_subagent(change, session_id)],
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
            title: self.title.clone(),
            kind: self.kind.clone(),
            state: Some("running".to_string()),
            ..SubagentChange::default()
        }))
    }
}

/// What a subagent says of its own session goes on the subagent's row. It would replace the chat's own otherwise.
fn keep_on_subagent(change: Change, session_id: &str) -> Change {
    let extra = match change {
        Change::Options(options) => one_field("configOptions", options),
        Change::Commands(commands) => one_field("availableCommands", commands),
        Change::Plan(entries) => one_field("plan", entries),
        Change::Title(title) => one_field("title", json!(title)),
        Change::SegmentExtra(fields) | Change::TurnExtra(fields) => fields,
        other => return other,
    };
    Change::Subagent(SubagentChange {
        agent_session_id: session_id.to_string(),
        extra,
        ..SubagentChange::default()
    })
}

fn one_field(name: &str, value: Value) -> Map<String, Value> {
    Map::from_iter([(name.to_string(), value)])
}
