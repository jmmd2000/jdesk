//! What differs between one agent and another.

use std::collections::BTreeMap;

use serde_json::{Value, json};

use crate::change::{Change, NewRequest, PromptEnd};
use crate::chat::Event;
use crate::line::{RawLine, SentRequests};
use crate::record::Agent as AgentKind;
use crate::translate::translate_standard;
use crate::trust::{RunKind, runs_in_json};

/// One agent's own ways. It reads no file and starts no process.
pub trait Agent: Send + Sync {
    fn kind(&self) -> AgentKind;

    /// The program to start, with its arguments and the variables it needs beyond the login shell's.
    fn command(&self) -> AgentCommand;

    /// What the helper says it can do, in `initialize`.
    fn client_capabilities(&self) -> Value;

    /// Whether the agent is signed in, by its reply to `auth/status`.
    /// The reply is `None` for an agent that has no `auth/status`.
    fn sign_in(&self, status: Option<&Value>) -> SignIn;

    /// The mode in which the agent asks before it acts.
    fn ask_first_mode(&self) -> &str;

    /// What one line from the agent says. `sent` tells which request a reply belongs to.
    fn translate(&self, line: &RawLine, sent: &SentRequests) -> Translated;

    /// Whether the line ends a turn that the agent started by itself.
    fn ends_late_turn(&self, line: &RawLine) -> bool;

    /// Whether the agent marks the end of a turn it started by itself. If not, such a turn ends after a silence.
    fn marks_late_turn_end(&self) -> bool;

    /// Whether the error in a reply to `session/resume` means that the session no longer exists.
    fn session_is_gone(&self, error: &Value) -> bool;

    /// The files that can make this agent run something without asking, as paths from the working folder.
    fn trust_files(&self) -> &[&'static str] {
        &[]
    }

    /// What one of `trust_files` makes the agent run. `None` when the text can't be understood.
    fn folder_runs(&self, _file: &str, text: &str) -> Option<Vec<(RunKind, String)>> {
        runs_in_json(text)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AgentCommand {
    pub program: String,
    pub arguments: Vec<String>,
    pub environment: BTreeMap<String, String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SignIn {
    Ready,
    Needed,
    /// The agent can't tell. A sign-in that is missing shows when the session is opened.
    Unknown,
}

/// What a line from an agent says.
#[derive(Debug, Clone, PartialEq)]
pub enum Translated {
    /// Nothing the record keeps. The trace has the line.
    Nothing,
    Update(Vec<Change>),
    Request(Box<NewRequest>),
    PromptEnded(PromptEnd),
}

/// Turns one line from the agent into events for the chat, and forgets the request it replies to.
pub fn read_line(
    agent: &dyn Agent,
    line: &RawLine,
    sent: &mut SentRequests,
    process: u32,
) -> Vec<Event> {
    let mut events = Vec::new();
    let place = line.place.clone();
    match agent.translate(line, sent) {
        Translated::Nothing => {}
        Translated::Update(changes) => events.push(Event::Update {
            process,
            line: place,
            changes,
        }),
        Translated::Request(request) => events.push(Event::RequestReceived {
            process,
            line: place,
            request,
        }),
        Translated::PromptEnded(end) => events.push(Event::TurnEnded {
            process,
            line: place,
            end,
        }),
    }
    if agent.ends_late_turn(line) {
        events.push(Event::LateTurnEnded {
            process,
            line: line.place.clone(),
        });
    }
    sent.note_reply(line);
    events
}

/// An agent that uses nothing beyond standard ACP.
#[derive(Debug, Clone)]
pub struct StandardAgent {
    pub kind: AgentKind,
    pub command: AgentCommand,
    pub trust_files: Vec<&'static str>,
}

impl Agent for StandardAgent {
    fn kind(&self) -> AgentKind {
        self.kind
    }

    fn command(&self) -> AgentCommand {
        self.command.clone()
    }

    fn client_capabilities(&self) -> Value {
        json!({
            "fs": { "readTextFile": false, "writeTextFile": false },
            "terminal": false,
            "elicitation": { "form": {} },
            "subagents": {},
        })
    }

    fn sign_in(&self, status: Option<&Value>) -> SignIn {
        match status.and_then(|status| status["state"].as_str()) {
            Some("authenticated") => SignIn::Ready,
            Some("unauthenticated") => SignIn::Needed,
            _ => SignIn::Unknown,
        }
    }

    fn ask_first_mode(&self) -> &str {
        "default"
    }

    fn translate(&self, line: &RawLine, sent: &SentRequests) -> Translated {
        translate_standard(line, sent)
    }

    fn ends_late_turn(&self, _line: &RawLine) -> bool {
        false
    }

    fn marks_late_turn_end(&self) -> bool {
        false
    }

    fn session_is_gone(&self, error: &Value) -> bool {
        const RESOURCE_NOT_FOUND: i64 = -32002;
        error["code"] == RESOURCE_NOT_FOUND
    }

    fn trust_files(&self) -> &[&'static str] {
        &self.trust_files
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::line::LinePlace;

    fn agent() -> StandardAgent {
        StandardAgent {
            kind: AgentKind::Claude,
            command: AgentCommand {
                program: "/bin/made-up".to_string(),
                arguments: Vec::new(),
                environment: BTreeMap::new(),
            },
            trust_files: Vec::new(),
        }
    }

    #[test]
    fn a_request_is_answered_once() {
        let mut sent = SentRequests::default();
        sent.note_sent("{\"id\":4,\"method\":\"session/prompt\"}");
        let place = LinePlace {
            segment_id: "segment".to_string(),
            number: 1,
        };
        // The agent numbers its own requests, so one may have the ID of a request sent to it.
        let request = "{\"id\":4,\"method\":\"session/request_permission\",\"params\":{}}";
        let reply = "{\"id\":4,\"result\":{\"stopReason\":\"end_turn\"}}";
        let mut read = |text: &str| {
            let line = RawLine::new(place.clone(), text);
            read_line(&agent(), &line, &mut sent, 2)
        };

        let asked = read(request);
        assert!(matches!(
            asked.as_slice(),
            [Event::RequestReceived { process: 2, .. }]
        ));
        assert!(matches!(
            read(reply).as_slice(),
            [Event::TurnEnded { process: 2, .. }]
        ));
        assert_eq!(read(reply), []);
    }

    #[test]
    fn a_reply_that_can_not_tell_is_not_a_missing_sign_in() {
        let state = |state: &str| agent().sign_in(Some(&json!({ "state": state })));
        assert_eq!(state("authenticated"), SignIn::Ready);
        assert_eq!(state("unauthenticated"), SignIn::Needed);
        assert_eq!(state("unknown"), SignIn::Unknown);
        assert_eq!(agent().sign_in(None), SignIn::Unknown);
    }
}
