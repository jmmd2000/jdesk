//! Claude Code, through the adapter `claude-agent-acp`.

mod servers;
mod subagents;
#[cfg(test)]
mod tests;

use std::collections::{BTreeMap, HashMap};
use std::path::Path;
use std::sync::{Mutex, PoisonError};

use serde_json::{Value, json};

use crate::adapter::{Adapter, with_cursors, with_effort_profiles};
use crate::agent::{
    Account, Agent, AgentCommand, Holder, ModeSetting, OpenCheck, SignIn, SignInCall,
    StandardAgent, TextSession, Translated,
};
use crate::child_mode::AgentMode;
use crate::line::{RawLine, SentRequests};
use crate::mcp_use::{ServerCall, StoredCall};
use crate::options::{OptionChoice, OptionKind};
use crate::own_server::{OwnServer, ServerFiles};
use crate::quota::MeterNews;
use crate::record::Agent as AgentKind;
use crate::settings::SharedMode;
use crate::setup::SetupFiles;
use crate::steering;
use crate::trust::RunKind;
use crate::user_server::UserServer;
use subagents::Subagents;

const SHARED_MODES: [AgentMode; 5] = [
    AgentMode {
        shared: SharedMode::Ask,
        id: "default",
        stays_in_folder: true,
    },
    AgentMode {
        shared: SharedMode::Edits,
        id: "acceptEdits",
        stays_in_folder: true,
    },
    AgentMode {
        shared: SharedMode::Auto,
        id: "auto",
        stays_in_folder: true,
    },
    AgentMode {
        shared: SharedMode::Full,
        id: "bypassPermissions",
        stays_in_folder: false,
    },
    AgentMode {
        shared: SharedMode::Plan,
        id: "plan",
        stays_in_folder: true,
    },
];

/// The agent of one chat. It remembers the chat's subagents, so each chat needs its own.
#[derive(Debug)]
pub struct ClaudeAgent {
    /// Does everything that Claude does by the standard.
    standard: StandardAgent,
    subagents: Mutex<Subagents>,
}

/// The agent's program, which the user installs.
pub const PROGRAM: &str = "claude";
/// What installs it, to run in a terminal.
pub const INSTALL_COMMAND: &str = "curl -fsSL https://claude.ai/install.sh | bash";

pub const ADAPTER: Adapter = Adapter {
    package: "@agentclientprotocol/claude-agent-acp",
    engine: "@anthropic-ai/claude-agent-sdk",
    program_variable: "CLAUDE_CODE_EXECUTABLE",
    needed_version_field: "minimumClaudeCodeVersion",
    update_command: "claude update",
};

/// The command that starts the adapter. `adapters` is the folder whose `node_modules` holds it, and `agent` is the
/// program that it runs.
pub fn command(adapters: &Path, agent: &Path) -> AgentCommand {
    // Without it Claude thinks and sends none of its thoughts.
    let environment = BTreeMap::from([(
        "CLAUDE_CODE_THINKING_DISPLAY".to_string(),
        "summarized".to_string(),
    )]);
    ADAPTER.command(adapters, agent, environment)
}

impl ClaudeAgent {
    pub fn new(command: AgentCommand) -> ClaudeAgent {
        ClaudeAgent {
            standard: StandardAgent {
                kind: AgentKind::Claude,
                command,
                sign_in_command: "claude auth login",
                // The two settings files hold hooks, and `.mcp.json` names MCP servers.
                trust_files: vec![
                    ".claude/settings.json",
                    ".claude/settings.local.json",
                    ".mcp.json",
                ],
                server_files: ServerFiles {
                    in_home: ".claude.json",
                    in_folder: ".mcp.json",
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
        with_effort_profiles(with_cursors(self.standard.client_capabilities()), &[])
    }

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

    fn quota_command(&self) -> Option<&str> {
        self.standard.quota_command()
    }

    fn answers_quota_status(&self) -> bool {
        true
    }

    fn bare_session(&self) -> Option<Value> {
        // No hook runs and no MCP server starts.
        let options = json!({ "settingSources": [], "strictMcpConfig": true });
        Some(json!({ "claudeCode": { "options": options } }))
    }

    /// Claude then has no tool at all, and keeps no file of the session.
    fn text_session(&self, _own_servers: &[String]) -> TextSession {
        let options = json!({
            "settingSources": [],
            "strictMcpConfig": true,
            "tools": [],
            "persistSession": false,
        });
        TextSession {
            command: self.command(),
            meta: Some(json!({ "claudeCode": { "options": options } })),
        }
    }

    fn quota_from_text(&self, text: &str) -> Option<Vec<MeterNews>> {
        self.standard.quota_from_text(text)
    }

    fn ask_first_mode(&self) -> &str {
        "default"
    }

    fn offers_mode(&self, mode: &str) -> bool {
        self.standard.offers_mode(mode)
    }

    fn shared_modes(&self) -> &'static [AgentMode] {
        &SHARED_MODES
    }

    fn complete_modes(&self, modes: &mut Vec<OptionChoice>) {
        self.standard.complete_modes(modes);
    }

    fn mode_setting<'a>(&'a self, mode: &'a str) -> ModeSetting<'a> {
        self.standard.mode_setting(mode)
    }

    fn translate(&self, line: &RawLine, sent: &SentRequests) -> Translated {
        if let Some(answer) = steering::answer(line, sent) {
            return answer;
        }
        let translated = self
            .subagents
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .translate(line, sent);
        servers::add_states(line, translated)
    }

    fn takes_messages(&self, initialized: &Value) -> bool {
        steering::is_offered(initialized)
    }

    fn turn_message(&self, session_id: &str, content: Vec<Value>) -> Option<(&'static str, Value)> {
        Some(steering::request(session_id, content))
    }

    /// The adapter gives such a message to Claude for the time after its present work.
    fn keeps_messages_for_requests(&self) -> bool {
        true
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

    fn open_check(&self) -> OpenCheck {
        // It lists what runs in a terminal, in the desktop app and through an adapter.
        OpenCheck::List {
            program: PROGRAM,
            arguments: &["agents", "--json"],
        }
    }

    fn holders(&self, text: &str, session_id: &str) -> Option<Vec<Holder>> {
        let sessions: Vec<Value> = serde_json::from_str(text).ok()?;
        let mut holders = Vec::new();
        for session in &sessions {
            let has_number = |other: &&Value| other["pid"] == session["pid"];
            // A process has one session. With two, one of them is of an older process with the same number.
            let is_certain = sessions.iter().filter(has_number).count() == 1;
            if session["sessionId"].as_str()? == session_id {
                holders.push(Holder {
                    process: i32::try_from(session["pid"].as_i64()?).ok()?,
                    opened_at: session["startedAt"].as_i64(),
                    is_idle: is_certain && session["status"] == "idle",
                });
            }
        }
        Some(holders)
    }

    /// Each program that carries Claude Code names it in the path, such as `.claude/remote` or `claude-agent-sdk`.
    fn is_own_program(&self, path: &str) -> bool {
        path.split('/').any(|part| part.contains("claude"))
    }

    /// The effort level that it gives is the one of the user's settings.
    fn told_options(&self) -> &'static [OptionKind] {
        &[OptionKind::Model]
    }

    fn session_is_open_elsewhere(&self, error: &Value) -> bool {
        self.standard.session_is_open_elsewhere(error)
    }

    fn marks_cancel(&self, prompt: &str) -> bool {
        prompt.trim().starts_with("[Request interrupted by user")
    }

    fn fills_gap(&self, reply: &str) -> bool {
        // Claude Code puts it after a turn that was cancelled, when the session is opened again.
        reply.trim() == "No response requested."
    }

    /// Claude ends the description of a skill with where it is from.
    fn skill_folders(&self) -> &[&'static str] {
        self.standard.skill_folders()
    }

    fn setup_files(&self) -> Option<SetupFiles> {
        Some(SetupFiles {
            instructions: &[".claude/CLAUDE.md"],
            skills: &[".claude/skills"],
        })
    }

    fn trust_files(&self) -> &[&'static str] {
        self.standard.trust_files()
    }

    fn folder_runs(&self, text: &str) -> Option<Vec<(RunKind, String)>> {
        self.standard.folder_runs(text)
    }

    fn server_files(&self) -> ServerFiles {
        self.standard.server_files()
    }

    fn own_servers(&self, text: &str, folders: &[String]) -> Option<Vec<OwnServer>> {
        self.standard.own_servers(text, folders)
    }

    fn user_servers(
        &self,
        text: &str,
        environment: &HashMap<String, String>,
    ) -> Option<Vec<UserServer>> {
        self.standard.user_servers(text, environment)
    }

    fn server_call(&self, call: &StoredCall) -> Option<ServerCall> {
        servers::call(call)
    }
}
