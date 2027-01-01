//! Antigravity, which speaks ACP by itself.

mod questions;
mod quota_text;
mod subagents;
#[cfg(test)]
mod tests;

use std::collections::{BTreeMap, HashMap};
use std::path::Path;
use std::sync::{Mutex, PoisonError};

use serde_json::{Value, json};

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
use crate::trust::RunKind;
use crate::user_server::UserServer;
use questions::Questions;
use quota_text::read_quota_text;
use subagents::Subagents;

const ASK_FIRST_MODE: &str = "default";
const SKILL_FOLDERS: &[&str] = &[
    ".agents/skills",
    ".gemini/skills",
    ".gemini/config/skills",
    ".gemini/antigravity-cli/skills",
];

/// The modes and their names. `accept-edits` and `auto` also write outside the workspace with no question.
const MODES: [(&str, &str); 4] = [
    (ASK_FIRST_MODE, "Default"),
    ("accept-edits", "Accept edits"),
    ("auto", "Auto"),
    ("plan", "Plan"),
];

const SHARED_MODES: [AgentMode; 4] = [
    AgentMode {
        shared: SharedMode::Ask,
        id: "default",
        stays_in_folder: true,
    },
    AgentMode {
        shared: SharedMode::Edits,
        id: "accept-edits",
        stays_in_folder: false,
    },
    AgentMode {
        shared: SharedMode::Auto,
        id: "auto",
        stays_in_folder: false,
    },
    AgentMode {
        shared: SharedMode::Plan,
        id: "plan",
        stays_in_folder: true,
    },
];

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
/// What installs it, to run in a terminal.
pub const INSTALL_COMMAND: &str = "curl -fsSL https://antigravity.google/cli/install.sh | bash";

pub fn command(agent: &Path) -> AgentCommand {
    AgentCommand {
        program: agent.display().to_string(),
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
                server_files: ServerFiles {
                    in_home: ".gemini/config/mcp_config.json",
                    in_folder: ".agents/mcp_config.json",
                },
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

    fn keeps_unused_sessions(&self) -> bool {
        true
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

    fn answers_quota_status(&self) -> bool {
        false
    }

    fn add_instructions(&self, params: &mut Value, text: &str) {
        params["_meta"]["antigravity"]["systemPrompt"] = json!({ "append": text });
    }

    fn bare_session(&self) -> Option<Value> {
        None
    }

    /// Antigravity has no way to leave out its tools or the user's own set-up.
    fn text_session(&self, own_servers: &[String]) -> TextSession {
        self.standard.text_session(own_servers)
    }

    fn quota_from_text(&self, text: &str) -> Option<Vec<MeterNews>> {
        read_quota_text(text)
    }

    fn ask_first_mode(&self) -> &str {
        ASK_FIRST_MODE
    }

    fn offers_mode(&self, mode: &str) -> bool {
        MODES.iter().any(|(value, _)| *value == mode)
    }

    fn shared_modes(&self) -> &'static [AgentMode] {
        &SHARED_MODES
    }

    /// A list that was stored by an older version of jdesk has only the first of them.
    fn complete_modes(&self, modes: &mut Vec<OptionChoice>) {
        if modes.is_empty() {
            return;
        }
        *modes = MODES
            .iter()
            .map(|(value, name)| OptionChoice {
                value: (*value).to_string(),
                name: (*name).to_string(),
            })
            .collect();
    }

    fn mode_setting<'a>(&'a self, mode: &'a str) -> ModeSetting<'a> {
        self.standard.mode_setting(mode)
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

    fn takes_messages(&self, initialized: &Value) -> bool {
        self.standard.takes_messages(initialized)
    }

    fn turn_message(&self, session_id: &str, content: Vec<Value>) -> Option<(&'static str, Value)> {
        self.standard.turn_message(session_id, content)
    }

    fn keeps_messages_for_requests(&self) -> bool {
        self.standard.keeps_messages_for_requests()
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

    fn open_check(&self) -> OpenCheck {
        OpenCheck::Processes {
            program: PROGRAM,
            shared: &[
                "server",
                "remote-control",
                "--hub",
                "--remote-control",
                "agentview",
            ],
        }
    }

    fn holders(&self, text: &str, session_id: &str) -> Option<Vec<Holder>> {
        self.standard.holders(text, session_id)
    }

    fn is_own_program(&self, path: &str) -> bool {
        self.standard.is_own_program(path)
    }

    /// After a load it says its own default, whatever the session ran on.
    fn told_options(&self) -> &'static [OptionKind] {
        self.standard.told_options()
    }

    fn session_is_open_elsewhere(&self, error: &Value) -> bool {
        self.standard.session_is_open_elsewhere(error)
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
            instructions: &[".gemini/GEMINI.md", ".gemini/AGENTS.md"],
            skills: SKILL_FOLDERS,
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

    /// A server is called through one tool, whose arguments name it.
    fn server_call(&self, call: &StoredCall) -> Option<ServerCall> {
        if call.extra.get("name")? != "call_mcp_tool" {
            return None;
        }
        // A long input is cut, and the copy in `args` has every name whole.
        let arguments = call.extra.get("args")?;
        Some(ServerCall {
            server: arguments["ServerName"].as_str()?.to_string(),
            tool: arguments["ToolName"].as_str()?.to_string(),
        })
    }
}
