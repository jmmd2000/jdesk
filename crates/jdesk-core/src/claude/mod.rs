//! Claude Code, through the adapter `claude-agent-acp`.

mod subagents;
#[cfg(test)]
mod tests;

use std::collections::BTreeMap;
use std::path::Path;
use std::sync::{Mutex, PoisonError};

use serde_json::{Value, json};

use crate::agent::{
    Account, Agent, AgentCommand, SessionSettings, SignIn, StandardAgent, Translated,
};
use crate::line::{RawLine, SentRequests};
use crate::quota::QuotaPool;
use crate::record::Agent as AgentKind;
use subagents::Subagents;

const ADAPTER: &str = "node_modules/@agentclientprotocol/claude-agent-acp/dist/index.js";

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
                command: AgentCommand {
                    program: "node".to_string(),
                    arguments: vec![adapters.join(ADAPTER).display().to_string()],
                    environment: BTreeMap::new(),
                },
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
        let mut capabilities = self.standard.client_capabilities();
        capabilities["session"] = json!({ "cursors": {} });
        capabilities
    }

    fn sign_in(&self, status: Option<&Value>) -> SignIn {
        self.standard.sign_in(status)
    }

    fn account(&self, line: &RawLine) -> Option<Account> {
        self.standard.account(line)
    }

    fn quota(&self, line: &RawLine) -> Option<Vec<QuotaPool>> {
        self.standard.quota(line)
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
        initialized["_meta"]["sessionRead"]["supported"] == true
    }

    /// The two settings files hold hooks, and `.mcp.json` names MCP servers.
    fn trust_files(&self) -> &[&str] {
        &[
            ".claude/settings.json",
            ".claude/settings.local.json",
            ".mcp.json",
        ]
    }
}
