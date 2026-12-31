//! Codex, through the adapter `codex-acp`.

mod calls;
#[cfg(test)]
mod tests;

use std::collections::BTreeMap;
use std::path::Path;
use std::sync::{Mutex, PoisonError};
use std::time::Duration;

use serde_json::{Value, json};

use crate::adapter::{adapter_command, reads_sessions, with_cursors};
use crate::agent::{
    Account, Agent, AgentCommand, SessionSettings, SignIn, SignInCall, StandardAgent, Translated,
};
use crate::line::{RawLine, SentRequests};
use crate::quota::QuotaPool;
use crate::record::Agent as AgentKind;
use calls::Calls;

/// The agent of one chat. It remembers the chat's subagents and running commands, so each chat needs its own.
#[derive(Debug)]
pub struct CodexAgent {
    /// Does everything that Codex does by the standard.
    standard: StandardAgent,
    calls: Mutex<Calls>,
}

impl CodexAgent {
    /// `adapters` is the folder whose `node_modules` holds the adapter.
    pub fn new(adapters: &Path) -> CodexAgent {
        // Codex reads `AGENTS.md` by itself. The setting is for this process only and leaves the user's file alone.
        let config = json!({ "project_doc_fallback_filenames": ["CLAUDE.md"] });
        let environment = BTreeMap::from([
            ("CODEX_CONFIG".to_string(), config.to_string()),
            ("NO_BROWSER".to_string(), "1".to_string()),
        ]);
        CodexAgent {
            standard: StandardAgent {
                kind: AgentKind::Codex,
                command: adapter_command(adapters, "codex-acp", environment),
            },
            calls: Mutex::default(),
        }
    }
}

impl Agent for CodexAgent {
    fn kind(&self) -> AgentKind {
        self.standard.kind()
    }

    fn command(&self) -> AgentCommand {
        self.standard.command()
    }

    fn client_capabilities(&self) -> Value {
        with_cursors(self.standard.client_capabilities())
    }

    /// Codex answers `unknown` until the sign-in call has been made.
    fn sign_in(&self, status: Option<&Value>) -> SignIn {
        self.standard.sign_in(status)
    }

    /// With a stored sign-in that works, the reply takes about two seconds. With one that has expired, the adapter
    /// starts a new sign-in and gives no reply until the user has finished it.
    fn sign_in_call(&self) -> Option<SignInCall> {
        Some(SignInCall {
            method_id: "chat-gpt",
            time_limit: Duration::from_secs(15),
            without_reply: SignIn::Needed,
        })
    }

    fn account(&self, line: &RawLine) -> Option<Account> {
        self.standard.account(line)
    }

    fn quota(&self, line: &RawLine) -> Option<Vec<QuotaPool>> {
        self.standard.quota(line)
    }

    /// Codex has no such command over ACP. The text `/usage` would go to the model, and cost tokens.
    fn quota_command(&self) -> Option<&str> {
        None
    }

    fn quota_from_text(&self, text: &str) -> Option<Vec<QuotaPool>> {
        self.standard.quota_from_text(text)
    }

    fn ask_first_mode(&self) -> &str {
        "read-only"
    }

    fn settings(&self, config_options: &Value) -> SessionSettings {
        SessionSettings::find(config_options, "id", ["model", "reasoning_effort", "mode"])
    }

    fn translate(&self, line: &RawLine, sent: &SentRequests) -> Translated {
        self.calls
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .translate(line, sent)
    }

    /// Codex starts no turn by itself. The end of a background command is an update to its old tool call.
    fn ends_late_turn(&self, _line: &RawLine) -> bool {
        false
    }

    fn marks_late_turn_end(&self) -> bool {
        false
    }

    /// A session that another program is writing is refused with another code, and still exists.
    fn session_is_gone(&self, error: &Value) -> bool {
        self.standard.session_is_gone(error)
    }

    fn reads_outside_chats(&self, initialized: &Value) -> bool {
        reads_sessions(initialized)
    }

    /// The file can name MCP servers.
    fn trust_files(&self) -> &[&str] {
        &[".codex/config.toml"]
    }
}
