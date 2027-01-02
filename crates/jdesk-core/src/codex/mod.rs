//! Codex, through the adapter `codex-acp`.

mod calls;
mod plan_mode;
mod servers;
#[cfg(test)]
mod tests;

use std::collections::{BTreeMap, HashMap};
use std::path::Path;
use std::sync::{Mutex, PoisonError};
use std::time::Duration;

use serde_json::{Map, Value, json};

use crate::adapter::{Adapter, with_cursors, with_effort_profiles};
use crate::agent::{
    Account, Agent, AgentCommand, Holder, ModeSetting, OpenCheck, SignIn, SignInCall,
    StandardAgent, TextSession, Translated,
};
use crate::child_mode::AgentMode;
use crate::line::{RawLine, SentRequests};
use crate::mcp_use::{ServerCall, StoredCall};
use crate::options::{OptionChoice, OptionKind};
use crate::own_server::{OwnServer, ServerFiles, own_servers_in_toml};
use crate::quota::MeterNews;
use crate::record::Agent as AgentKind;
use crate::settings::SharedMode;
use crate::setup::SetupFiles;
use crate::steering;
use crate::trust::{RunKind, runs_in_toml};
use crate::user_server::{UserServer, user_servers_in_toml};
use calls::Calls;
use plan_mode::PlanMode;

const SHARED_MODES: [AgentMode; 5] = [
    AgentMode {
        shared: SharedMode::Ask,
        id: "read-only",
        stays_in_folder: true,
    },
    AgentMode {
        shared: SharedMode::Edits,
        id: "workspace-write",
        stays_in_folder: true,
    },
    AgentMode {
        shared: SharedMode::Auto,
        id: "agent",
        stays_in_folder: true,
    },
    AgentMode {
        shared: SharedMode::Full,
        id: "agent-full-access",
        stays_in_folder: false,
    },
    AgentMode {
        shared: SharedMode::Plan,
        id: "plan",
        stays_in_folder: true,
    },
];

/// The agent of one chat. It remembers the chat's subagents and running commands, so each chat needs its own.
#[derive(Debug)]
pub struct CodexAgent {
    /// Does everything that Codex does by the standard.
    standard: StandardAgent,
    calls: Mutex<Calls>,
    plan_mode: Mutex<PlanMode>,
}

const SKILL_FOLDERS: &[&str] = &[".agents/skills", ".codex/skills"];

/// The agent's program, which the user installs.
pub const PROGRAM: &str = "codex";
/// What installs it, to run in a terminal.
pub const INSTALL_COMMAND: &str = "curl -fsSL https://chatgpt.com/codex/install.sh | sh";

pub const ADAPTER: Adapter = Adapter {
    package: "@agentclientprotocol/codex-acp",
    engine: "@openai/codex",
    program_variable: "CODEX_PATH",
    needed_version_field: "minimumCodexVersion",
    update_command: "codex update",
};

/// The variable with settings that hold for one process only, as JSON.
const CONFIG: &str = "CODEX_CONFIG";

/// The command that starts the adapter. `adapters` is the folder whose `node_modules` holds it, and `agent` is the
/// program that it runs.
pub fn command(adapters: &Path, agent: &Path) -> AgentCommand {
    // Codex reads `AGENTS.md` by itself, and by default asks questions only in its plan mode.
    // The settings are for this process only and leave the user's file alone.
    let config = json!({
        "project_doc_fallback_filenames": ["CLAUDE.md"],
        "features": { "default_mode_request_user_input": true },
    });
    let environment = BTreeMap::from([(CONFIG.to_string(), config.to_string())]);
    ADAPTER.command(adapters, agent, environment)
}

impl CodexAgent {
    pub fn new(command: AgentCommand) -> CodexAgent {
        CodexAgent {
            standard: StandardAgent {
                kind: AgentKind::Codex,
                command,
                sign_in_command: "codex login",
                // The file can name MCP servers and commands.
                trust_files: vec![".codex/config.toml"],
                server_files: ServerFiles {
                    in_home: ".codex/config.toml",
                    in_folder: ".codex/config.toml",
                },
            },
            calls: Mutex::default(),
            plan_mode: Mutex::default(),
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
        with_effort_profiles(
            with_cursors(self.standard.client_capabilities()),
            &["recommendedValue"],
        )
    }

    /// Codex answers `unknown` when it needs more than a tenth of a second, which is usual at a start.
    fn sign_in(&self, status: Option<&Value>) -> SignIn {
        self.standard.sign_in(status)
    }

    /// This method uses the stored sign-in when it still works. When it does not, the adapter would ask the client to
    /// show a page, and it fails at once because jdesk does not offer that. The method `chat-gpt` would open a browser.
    fn sign_in_call(&self) -> Option<SignInCall> {
        Some(SignInCall {
            method_id: "chat-gpt-device-code",
            time_limit: Duration::from_secs(15),
        })
    }

    fn sign_in_command(&self) -> &str {
        self.standard.sign_in_command()
    }

    fn account(&self, line: &RawLine) -> Option<Account> {
        self.standard.account(line)
    }

    /// Codex has no such command over ACP. The text `/usage` would go to the model, and cost tokens.
    fn quota_command(&self) -> Option<&str> {
        None
    }

    fn answers_quota_status(&self) -> bool {
        true
    }

    fn bare_session(&self) -> Option<Value> {
        None
    }

    /// Codex keeps its tool for edits, which asks first in the read-only mode, and it reads the user's own `AGENTS.md`.
    fn text_session(&self, own_servers: &[String]) -> TextSession {
        let servers: Map<String, Value> = own_servers
            .iter()
            .map(|name| (name.clone(), json!({ "enabled": false })))
            .collect();
        let config = json!({
            "features": {
                "shell_tool": false, "unified_exec": false, "view_image": false, "multi_agent": false,
                "apps": false, "plugins": false, "hooks": false, "goals": false,
            },
            "web_search": "disabled",
            "project_doc_max_bytes": 0,
            "skills": { "include_instructions": false },
            "mcp_servers": servers,
        });
        let mut command = self.command();
        command
            .environment
            .insert(CONFIG.to_string(), config.to_string());
        TextSession {
            command,
            meta: Some(json!({ "codex": { "ephemeral": true } })),
        }
    }

    fn quota_from_text(&self, text: &str) -> Option<Vec<MeterNews>> {
        self.standard.quota_from_text(text)
    }

    fn ask_first_mode(&self) -> &str {
        "read-only"
    }

    fn offers_mode(&self, mode: &str) -> bool {
        self.standard.offers_mode(mode)
    }

    fn shared_modes(&self) -> &'static [AgentMode] {
        &SHARED_MODES
    }

    fn complete_modes(&self, modes: &mut Vec<OptionChoice>) {
        plan_mode::add_to(modes);
    }

    fn mode_setting<'a>(&'a self, mode: &'a str) -> ModeSetting<'a> {
        plan_mode::setting(mode, self.ask_first_mode())
    }

    fn translate(&self, line: &RawLine, sent: &SentRequests) -> Translated {
        if let Some(answer) = steering::answer(line, sent) {
            return answer;
        }
        let translated = self
            .calls
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .translate(line, sent);
        let translated = servers::add_states(translated);
        self.plan_mode
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .place(line, translated)
    }

    fn takes_messages(&self, initialized: &Value) -> bool {
        steering::is_offered(initialized)
    }

    fn turn_message(&self, session_id: &str, content: Vec<Value>) -> Option<(&'static str, Value)> {
        Some(steering::request(session_id, content))
    }

    fn keeps_messages_for_requests(&self) -> bool {
        self.standard.keeps_messages_for_requests()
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

    fn open_check(&self) -> OpenCheck {
        OpenCheck::Resume
    }

    fn holders(&self, text: &str, session_id: &str) -> Option<Vec<Holder>> {
        self.standard.holders(text, session_id)
    }

    fn is_own_program(&self, path: &str) -> bool {
        self.standard.is_own_program(path)
    }

    fn told_options(&self) -> &'static [OptionKind] {
        &[OptionKind::Model, OptionKind::Effort]
    }

    fn session_is_open_elsewhere(&self, error: &Value) -> bool {
        error["data"]["reason"] == "thread_active_writer"
    }

    fn marks_cancel(&self, prompt: &str) -> bool {
        self.standard.marks_cancel(prompt)
    }

    fn fills_gap(&self, reply: &str) -> bool {
        self.standard.fills_gap(reply)
    }

    fn skill_folders(&self) -> &[&'static str] {
        SKILL_FOLDERS
    }

    fn setup_files(&self) -> Option<SetupFiles> {
        Some(SetupFiles {
            instructions: &[".codex/AGENTS.md"],
            skills: SKILL_FOLDERS,
        })
    }

    fn trust_files(&self) -> &[&'static str] {
        self.standard.trust_files()
    }

    fn folder_runs(&self, text: &str) -> Option<Vec<(RunKind, String)>> {
        runs_in_toml(text)
    }

    fn server_files(&self) -> ServerFiles {
        self.standard.server_files()
    }

    fn own_servers(&self, text: &str, _folders: &[String]) -> Option<Vec<OwnServer>> {
        own_servers_in_toml(text)
    }

    fn user_servers(
        &self,
        text: &str,
        environment: &HashMap<String, String>,
    ) -> Option<Vec<UserServer>> {
        user_servers_in_toml(text, environment)
    }

    fn server_call(&self, call: &StoredCall) -> Option<ServerCall> {
        servers::call(call)
    }
}
