//! Reads what an agent says of subagents that have a session of their own.
//!
//! A `subagent_update` announces the subagent, its updates come under its session ID, and a `session_message` carries
//! its prompt down and its answer back.

use std::collections::HashMap;

use serde_json::{Map, Value, json};

use crate::agent::Translated;
use crate::change::{Change, SubagentChange};
use crate::line::{RawLine, SentRequests};
use crate::translate::translate_standard;

/// The subagents of one agent process.
#[derive(Debug, Default)]
pub struct SubagentSessions {
    /// Whether the call that started each one is known, by the subagent's session ID.
    sessions: HashMap<String, bool>,
}

impl SubagentSessions {
    pub fn translate(&mut self, line: &RawLine, sent: &SentRequests) -> Translated {
        if is_new_process(line, sent) {
            *self = SubagentSessions::default();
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
                    .map(|change| self.place(change, session_id))
                    .collect();
                Translated::Update(changes)
            }
            other => other,
        }
    }

    pub fn contains(&self, session_id: &str) -> bool {
        self.sessions.contains_key(session_id)
    }

    /// Reads a message between a subagent and its parent as a message in the subagent's session: its prompt as the
    /// user's, and its answer as its own. `None` when the line is something else, or names no known subagent.
    ///
    /// The same message comes to both sessions. The copy of the prompt in the parent's session tells which call started
    /// the subagent. The other copy there says nothing, and neither does a line that only joins the IDs of the two.
    fn read_session_message(&mut self, line: &RawLine, sent: &SentRequests) -> Option<Translated> {
        let params = &line.message["params"];
        let update = &params["update"];
        if update["sessionUpdate"] != "session_message" {
            return None;
        }
        if update.get("content").is_none() {
            return Some(Translated::Nothing);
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
            let is_prompt = kind == "user_message_chunk";
            let launch = is_prompt
                .then(|| self.note_launch(subagent, &update["messageId"]))
                .flatten();
            return Some(match launch {
                Some(change) => Translated::Update(vec![change]),
                None => Translated::Nothing,
            });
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

    /// Joins a subagent to the call that started it, by the ID of its first prompt.
    fn note_launch(&mut self, subagent: &Value, message_id: &Value) -> Option<Change> {
        let session_id = subagent.as_str()?;
        let has_launch = self.sessions.get_mut(session_id)?;
        if *has_launch {
            return None;
        }
        let agent_tool_id = launch_call(message_id.as_str()?)?.to_string();
        *has_launch = true;
        Some(Change::Subagent(SubagentChange {
            agent_session_id: session_id.to_string(),
            agent_tool_id: Some(agent_tool_id),
            ..SubagentChange::default()
        }))
    }

    fn is_subagent(&self, session_id: &Value) -> bool {
        session_id
            .as_str()
            .is_some_and(|session_id| self.contains(session_id))
    }

    /// Gives a change to the subagent it belongs to. `session_id` is the session that the line names.
    fn place(&mut self, change: Change, session_id: &str) -> Change {
        let in_subagent = self.contains(session_id);
        match change {
            Change::Subagent(mut subagent) => {
                self.sessions
                    .entry(subagent.agent_session_id.clone())
                    .or_insert(false);
                if in_subagent {
                    let parent = json!(session_id);
                    subagent.extra.insert("parentSessionId".to_string(), parent);
                }
                Change::Subagent(subagent)
            }
            change if in_subagent => keep_on_subagent(change, session_id),
            change => change,
        }
    }
}

/// The call in the ID of a subagent's prompt. Claude gives the prompt the ID of the call, or `<session>:prompt:<number>`
/// when no call started the subagent. Codex gives it `<call>:to:<subagent>`.
fn launch_call(message_id: &str) -> Option<&str> {
    if message_id.contains(":prompt:") {
        return None;
    }
    message_id.split(":to:").next()
}

/// Whether the line is a new process's reply to `initialize`. What was known of the subagents before is then out of date.
pub fn is_new_process(line: &RawLine, sent: &SentRequests) -> bool {
    line.message.get("method").is_none() && sent.method(&line.message["id"]) == Some("initialize")
}

/// What a subagent says of its own session goes on the subagent's row. It would replace the chat's own otherwise.
fn keep_on_subagent(change: Change, session_id: &str) -> Change {
    let extra = match change {
        Change::Options(options) => one_field("options", json!(options)),
        Change::Chosen(chosen) => one_field("chosen", json!(chosen)),
        Change::Commands(commands) => one_field("commands", json!(commands)),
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
