//! Claude Code, through the adapter `claude-agent-acp`.

mod subagents;
#[cfg(test)]
mod tests;

use std::collections::BTreeMap;
use std::path::Path;
use std::sync::{Mutex, PoisonError};

use serde_json::Value;

use crate::adapter::{adapter_command, reads_sessions, with_cursors};
use crate::agent::{
    Account, Agent, AgentCommand, SessionSettings, SignIn, SignInCall, StandardAgent, Translated,
};
use crate::line::{RawLine, SentRequests};
use crate::quota::MeterNews;
use crate::record::Agent as AgentKind;
use subagents::Subagents;

/// The agent of one chat. It remembers the chat's subagents, so each chat needs its own.
#[derive(Debug)]
pub struct ClaudeAgent {
    /// Does everything that Claude does by the standard.
    standard: StandardAgent,
    subagents: Mutex<Subagents>,
}

impl ClaudeAgent {
    /// `adapters` is the folder whose `node_modules` holds the adapter.
    pub fn new(adapters: &Path) -> ClaudeAgent {
        ClaudeAgent {
            standard: StandardAgent {
                kind: AgentKind::Claude,
                command: adapter_command(adapters, "claude-agent-acp", BTreeMap::new()),
                // The two settings files hold hooks, and `.mcp.json` names MCP servers.
                trust_files: vec![
                    ".claude/settings.json",
                    ".claude/settings.local.json",
                    ".mcp.json",
                ],
            },
            subagents: Mutex::default(),
        }
    }
}

impl Agent for ClaudeAgent {
    fn kind(&self) -> AgentKind {
        self.standard.kind()
    }

    fn command(&self) -> AgentCommand {
        self.standard.command()
    }

    fn client_capabilities(&self) -> Value {
        with_cursors(self.standard.client_capabilities())
    }

    fn sign_in(&self, status: Option<&Value>) -> SignIn {
        self.standard.sign_in(status)
    }

    fn sign_in_call(&self) -> Option<SignInCall> {
        self.standard.sign_in_call()
    }

    fn account(&self, line: &RawLine) -> Option<Account> {
        self.standard.account(line)
    }

    fn quota_command(&self) -> Option<&str> {
        self.standard.quota_command()
    }

    fn quota_from_text(&self, text: &str) -> Option<Vec<MeterNews>> {
        self.standard.quota_from_text(text)
    }

    fn ask_first_mode(&self) -> &str {
        "default"
    }

    fn settings(&self, config_options: &Value) -> SessionSettings {
        SessionSettings::find(config_options, "id", ["model", "effort", "mode"])
    }

    fn translate(&self, line: &RawLine, sent: &SentRequests) -> Translated {
        self.subagents
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .translate(line, sent)
    }

    /// The adapter gives the session's running total once Claude has finished a piece of work.
    fn ends_late_turn(&self, line: &RawLine) -> bool {
        let update = &line.message["params"]["update"];
        update["sessionUpdate"] == "usage_update" && update["cumulativeUsage"].is_object()
    }

    fn marks_late_turn_end(&self) -> bool {
        true
    }

    fn session_is_gone(&self, error: &Value) -> bool {
        self.standard.session_is_gone(error)
    }

    fn reads_outside_chats(&self, initialized: &Value) -> bool {
        reads_sessions(initialized)
    }

    fn trust_files(&self) -> &[&'static str] {
        self.standard.trust_files()
    }
}
