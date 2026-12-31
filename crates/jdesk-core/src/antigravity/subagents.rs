//! Puts what Antigravity says about its subagents in the standard's terms.
//!
//! A call to `invoke_subagent` starts a subagent, and holds its role, its model and its prompt. The ID of that call stands
//! in for the session ID, because a subagent has no session of its own here. Its tool calls, when they are sent, arrive in
//! the chat's session with IDs in the form `<subagent>:<call>`. Nothing tells when a subagent is done, so it counts as
//! done when the turn ends. What a subagent says is not sent.

use std::collections::{BTreeMap, BTreeSet};

use serde_json::{Map, Value, json};

use crate::agent::Translated;
use crate::change::{Change, MessagePiece, NewRequest, SubagentChange, ToolCallChange};
use crate::line::{RawLine, SentRequests};
use crate::record::Role;
use crate::subagents::is_new_process;
use crate::translate::translate_standard;

/// The tool that starts a subagent.
const LAUNCH_TOOL: &str = "invoke_subagent";

/// The subagents of one agent process. Each has a row ID: the ID of the call that started it, or its own when that call
/// is not known.
#[derive(Debug, Default)]
pub struct Subagents {
    /// Whether each subagent is running, by its row ID.
    running: BTreeMap<String, bool>,
    /// The row ID of each subagent that made a call, by the ID in front of its calls.
    rows: BTreeMap<String, String>,
    /// The words that each subagent of this turn was started with, by its row ID, until it makes a call.
    silent_launches: BTreeMap<String, BTreeSet<String>>,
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
                self.place_request(&mut request);
                Translated::Request(request)
            }
            Translated::PromptEnded { mut changes, end } => {
                changes.extend(self.end_all());
                Translated::PromptEnded { changes, end }
            }
            other @ (Translated::Nothing | Translated::MessageAnswered { .. }) => other,
        }
    }

    fn place(&mut self, change: Change) -> Vec<Change> {
        let Change::ToolCall(mut call) = change else {
            return vec![change];
        };
        let Some(subagent_id) = subagent_of(&call.agent_tool_id).map(str::to_string) else {
            let news = self.note_launch(&call);
            return [Change::ToolCall(call)].into_iter().chain(news).collect();
        };
        let row_id = self.find_row(&subagent_id, &call);
        let news = self.note_call(&row_id, call.starts_call);
        call.session_id = row_id;
        news.into_iter().chain([Change::ToolCall(call)]).collect()
    }

    /// The row of a subagent that makes a call. It has one of its own when the call that started it isn't clear.
    fn find_row(&mut self, subagent_id: &str, call: &ToolCallChange) -> String {
        if let Some(row_id) = self.rows.get(subagent_id) {
            return row_id.clone();
        }
        let row_id = match self.find_launch(call) {
            Some(launch_id) => {
                self.silent_launches.remove(&launch_id);
                launch_id
            }
            None => subagent_id.to_string(),
        };
        self.rows.insert(subagent_id.to_string(), row_id.clone());
        row_id
    }

    /// Nothing that is sent joins a subagent to the call that started it. With several to choose from, it is the one
    /// whose own words are in the subagent's first call, such as the name of a file that no other was asked to read.
    fn find_launch(&self, call: &ToolCallChange) -> Option<String> {
        if self.silent_launches.len() == 1 {
            return self.silent_launches.keys().next().cloned();
        }
        let call_words = words(call.input.as_deref().unwrap_or_default());
        let mut matches = self.silent_launches.iter().filter(|(id, launch_words)| {
            let is_in_another = |word: &String| {
                self.silent_launches
                    .iter()
                    .any(|(other_id, other_words)| other_id != *id && other_words.contains(word))
            };
            launch_words
                .intersection(&call_words)
                .any(|word| !is_in_another(word))
        });
        let (launch_id, _) = matches.next()?;
        matches.next().is_none().then(|| launch_id.clone())
    }

    /// Gives the subagent's row when it is new, and marks it as running when it starts to work again.
    fn note_call(&mut self, row_id: &str, starts_call: bool) -> Option<Change> {
        match self.running.get(row_id) {
            None => {}
            Some(false) if starts_call => {}
            Some(_) => return None,
        }
        self.running.insert(row_id.to_string(), true);
        Some(Change::Subagent(SubagentChange {
            agent_session_id: row_id.to_string(),
            state: Some("running".to_string()),
            ..SubagentChange::default()
        }))
    }

    /// The row and the prompt of the subagent that a call starts.
    fn note_launch(&mut self, call: &ToolCallChange) -> Vec<Change> {
        if call.extra.get("name").and_then(Value::as_str) != Some(LAUNCH_TOOL) {
            return Vec::new();
        }
        let id = &call.agent_tool_id;
        if matches!(call.status.as_deref(), Some("failed" | "cancelled")) {
            return self.end_launch(id, call.status.clone());
        }
        // The later lines of a call repeat its input.
        if !call.starts_call {
            return Vec::new();
        }
        let input: Value = call
            .input
            .as_deref()
            .and_then(|input| serde_json::from_str(input).ok())
            .unwrap_or_default();
        self.running.insert(id.clone(), true);
        let started_with = [&input["Role"], &input["Prompt"]]
            .map(|text| text.as_str().unwrap_or_default())
            .join(" ");
        self.silent_launches
            .insert(id.clone(), words(&started_with));

        let mut extra = Map::new();
        if let Some(model) = input["Model"].as_str() {
            extra.insert("chosen".to_string(), json!({ "model": model }));
        }
        let subagent = Change::Subagent(SubagentChange {
            agent_session_id: id.clone(),
            agent_tool_id: Some(id.clone()),
            title: input["Role"].as_str().map(str::to_string),
            kind: input["TypeName"].as_str().map(str::to_string),
            state: Some("running".to_string()),
            extra,
            ..SubagentChange::default()
        });
        let prompt = input["Prompt"].as_str().map(|text| {
            Change::Message(MessagePiece {
                session_id: id.clone(),
                role: Role::User,
                agent_message_id: None,
                text: text.to_string(),
                image: None,
                other_content: None,
                extra: Map::new(),
            })
        });
        [subagent].into_iter().chain(prompt).collect()
    }

    /// Ends the row of a call that started nothing after all.
    fn end_launch(&mut self, id: &str, stop_reason: Option<String>) -> Vec<Change> {
        self.silent_launches.remove(id);
        let is_running = self.running.insert(id.to_string(), false);
        if is_running != Some(true) {
            return Vec::new();
        }
        vec![Change::Subagent(SubagentChange {
            agent_session_id: id.to_string(),
            state: Some("idle".to_string()),
            stop_reason,
            ..SubagentChange::default()
        })]
    }

    fn end_all(&mut self) -> Vec<Change> {
        self.silent_launches.clear();
        let mut changes = Vec::new();
        for (row_id, is_running) in &mut self.running {
            if *is_running {
                *is_running = false;
                changes.push(Change::Subagent(SubagentChange {
                    agent_session_id: row_id.clone(),
                    state: Some("idle".to_string()),
                    ..SubagentChange::default()
                }));
            }
        }
        changes
    }

    fn place_request(&self, request: &mut NewRequest) {
        let Some(subagent_id) = request.agent_tool_id.as_deref().and_then(subagent_of) else {
            return;
        };
        let row_id = match self.rows.get(subagent_id) {
            Some(row_id) => row_id.clone(),
            None => subagent_id.to_string(),
        };
        if let Some(call) = &mut request.tool_call {
            call.session_id = row_id.clone();
        }
        request.session_id = row_id;
    }
}

/// The words and file names in a text. Short ones say too little to tell two texts apart.
fn words(text: &str) -> BTreeSet<String> {
    text.split(|character: char| !character.is_alphanumeric() && !"._-".contains(character))
        .map(|word| word.trim_matches(['.', '_', '-']).to_lowercase())
        .filter(|word| word.chars().count() >= 4)
        .collect()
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
