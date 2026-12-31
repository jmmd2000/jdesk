//! Antigravity, which speaks ACP by itself.

mod quota_text;
mod subagents;
#[cfg(test)]
mod tests;

use std::collections::BTreeMap;
use std::sync::{Mutex, PoisonError};

use serde_json::{Value, json};

use crate::agent::{
    Account, Agent, AgentCommand, SessionSettings, SignIn, SignInCall, StandardAgent, Translated,
};
use crate::line::{RawLine, SentRequests};
use crate::quota::QuotaPool;
use crate::record::Agent as AgentKind;
use quota_text::read_quota_text;
use subagents::Subagents;

const ASK_FIRST_MODE: &str = "default";

/// The modes known to ask before a write outside the chat's folder.
///
/// `accept-edits` says that it covers the workspace, and it also writes outside it with no question. `auto` lets edits
/// through as well, and nothing says that `plan` asks.
const OFFERED_MODES: [&str; 1] = [ASK_FIRST_MODE];

/// The agent of one chat. It remembers the chat's subagents, so each chat needs its own.
#[derive(Debug)]
pub struct AntigravityAgent {
    /// Does everything that Antigravity does by the standard.
    standard: StandardAgent,
    subagents: Mutex<Subagents>,
}

impl AntigravityAgent {
    pub fn new() -> AntigravityAgent {
        AntigravityAgent {
            standard: StandardAgent {
                kind: AgentKind::Antigravity,
                command: AgentCommand {
                    program: "agy".to_string(),
                    arguments: vec!["acp".to_string()],
                    environment: BTreeMap::new(),
                },
            },
            subagents: Mutex::default(),
        }
    }
}

impl Default for AntigravityAgent {
    fn default() -> AntigravityAgent {
        AntigravityAgent::new()
    }
}

impl Agent for AntigravityAgent {
    fn kind(&self) -> AgentKind {
        self.standard.kind()
    }

    fn command(&self) -> AgentCommand {
        self.standard.command()
    }

    /// Declaring `subagents` changes nothing in what Antigravity sends.
    fn client_capabilities(&self) -> Value {
        json!({
            "fs": { "readTextFile": false, "writeTextFile": false },
            "terminal": false,
        })
    }

    /// Antigravity has no `auth/status`, so this can't tell.
    fn sign_in(&self, status: Option<&Value>) -> SignIn {
        self.standard.sign_in(status)
    }

    fn sign_in_call(&self) -> Option<SignInCall> {
        self.standard.sign_in_call()
    }

    fn account(&self, line: &RawLine) -> Option<Account> {
        self.standard.account(line)
    }

    fn quota(&self, line: &RawLine) -> Option<Vec<QuotaPool>> {
        self.standard.quota(line)
    }

    /// The command costs no tokens.
    fn quota_command(&self) -> Option<&str> {
        Some("/usage")
    }

    fn quota_from_text(&self, text: &str) -> Option<Vec<QuotaPool>> {
        read_quota_text(text)
    }

    fn ask_first_mode(&self) -> &str {
        ASK_FIRST_MODE
    }

    /// The mode's list of values holds only the modes that jdesk offers.
    fn settings(&self, config_options: &Value) -> SessionSettings {
        let mut settings =
            SessionSettings::find(config_options, "id", ["model", "thought_level", "mode"]);
        let modes = settings
            .mode
            .as_mut()
            .and_then(|mode| mode["options"].as_array_mut());
        if let Some(modes) = modes {
            modes.retain(|mode| {
                mode["value"]
                    .as_str()
                    .is_some_and(|value| OFFERED_MODES.contains(&value))
            });
        }
        settings
    }

    fn translate(&self, line: &RawLine, sent: &SentRequests) -> Translated {
        self.subagents
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .translate(line, sent)
    }

    /// Antigravity starts no turn by itself. A prompt's turn stays open until its background commands have ended.
    fn ends_late_turn(&self, _line: &RawLine) -> bool {
        false
    }

    fn marks_late_turn_end(&self) -> bool {
        false
    }

    /// A missing session gets the same general error as any other failure, so every failed resume counts.
    fn session_is_gone(&self, _error: &Value) -> bool {
        true
    }

    /// A chat from outside comes in with `session/load`, which opens it.
    fn reads_outside_chats(&self, _initialized: &Value) -> bool {
        false
    }

    /// No file is known to make Antigravity run something without asking.
    fn trust_files(&self) -> &[&str] {
        &[]
    }
}
