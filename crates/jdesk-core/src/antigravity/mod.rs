//! Antigravity, which speaks ACP by itself.

mod questions;
mod quota_text;
mod subagents;
#[cfg(test)]
mod tests;

use std::collections::BTreeMap;
use std::sync::{Mutex, PoisonError};

use serde_json::{Value, json};

use crate::agent::{Account, Agent, AgentCommand, SignIn, SignInCall, StandardAgent, Translated};
use crate::line::{RawLine, SentRequests};
use crate::quota::MeterNews;
use crate::record::Agent as AgentKind;
use crate::trust::RunKind;
use questions::Questions;
use quota_text::read_quota_text;
use subagents::Subagents;

const ASK_FIRST_MODE: &str = "default";

/// The modes known to ask before a write outside the chat's folder.
///
/// `accept-edits` says that it covers the workspace, and it also writes outside it with no question. `auto` lets edits
/// through as well, and nothing says that `plan` asks.
const OFFERED_MODES: [&str; 1] = [ASK_FIRST_MODE];

/// The agent of one chat. It remembers the chat's subagents and questions, so each chat needs its own.
#[derive(Debug)]
pub struct AntigravityAgent {
    /// Does everything that Antigravity does by the standard.
    standard: StandardAgent,
    subagents: Mutex<Subagents>,
    questions: Mutex<Questions>,
}

/// The program, which speaks ACP without an adapter.
pub const PROGRAM: &str = "agy";

pub fn command() -> AgentCommand {
    AgentCommand {
        program: PROGRAM.to_string(),
        arguments: vec!["acp".to_string()],
        environment: BTreeMap::new(),
    }
}

impl AntigravityAgent {
    pub fn new(command: AgentCommand) -> AntigravityAgent {
        AntigravityAgent {
            standard: StandardAgent {
                kind: AgentKind::Antigravity,
                command,
                sign_in_command: PROGRAM,
                // No file is known to make Antigravity run something without asking.
                trust_files: Vec::new(),
            },
            subagents: Mutex::default(),
            questions: Mutex::default(),
        }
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

    fn sign_in_command(&self) -> &str {
        self.standard.sign_in_command()
    }

    fn account(&self, line: &RawLine) -> Option<Account> {
        self.standard.account(line)
    }

    /// The command costs no tokens.
    fn quota_command(&self) -> Option<&str> {
        Some("/usage")
    }

    fn quota_from_text(&self, text: &str) -> Option<Vec<MeterNews>> {
        read_quota_text(text)
    }

    fn ask_first_mode(&self) -> &str {
        ASK_FIRST_MODE
    }

    fn offers_mode(&self, mode: &str) -> bool {
        OFFERED_MODES.contains(&mode)
    }

    fn translate(&self, line: &RawLine, sent: &SentRequests) -> Translated {
        let translated = self
            .subagents
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .translate(line, sent);
        self.questions
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .place(translated, line, sent)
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

    fn skill_folders(&self) -> &[&'static str] {
        &[
            ".agents/skills",
            ".gemini/skills",
            ".gemini/config/skills",
            ".gemini/antigravity-cli/skills",
        ]
    }

    fn trust_files(&self) -> &[&'static str] {
        self.standard.trust_files()
    }

    fn folder_runs(&self, text: &str) -> Option<Vec<(RunKind, String)>> {
        self.standard.folder_runs(text)
    }
}
