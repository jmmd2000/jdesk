//! What differs between one agent and another.

use std::collections::{BTreeMap, HashMap};
use std::time::Duration;

use serde::Serialize;
use serde_json::{Value, json};

use crate::change::{ALLOWED_BY, Change, NewRequest, PromptEnd};
use crate::chat::Event;
use crate::child_mode::AgentMode;
use crate::line::{RawLine, SentRequests};
use crate::mcp_use::{ServerCall, StoredCall};
use crate::options::{OptionChoice, OptionKind};
use crate::own_server::{OwnServer, ServerFiles, own_servers_in_json};
use crate::quota::MeterNews;
use crate::record::Agent as AgentKind;
use crate::setup::SetupFiles;
use crate::translate::translate_standard;
use crate::trust::{RunKind, runs_in_json};
use crate::user_server::{UserServer, user_servers_in_json};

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

    /// The request that finds out whether the stored sign-in still works. A session opens without it. `None` when the agent
    /// has none.
    fn sign_in_call(&self) -> Option<SignInCall>;

    /// What the user runs in a terminal to sign the agent in again.
    fn sign_in_command(&self) -> &str;

    /// The account the agent uses, if the line tells of it.
    fn account(&self, line: &RawLine) -> Option<Account>;

    /// The agent's own command that prints how much of the plan is used, sent as a prompt.
    /// `None` when the agent has no such command, or tells of the plan by itself.
    fn quota_command(&self) -> Option<&str>;

    /// Whether the agent tells how much of the plan is used in the reply to `quota/status`.
    fn answers_quota_status(&self) -> bool;

    /// Adds a text to the agent's own instructions, in the request that opens a session.
    fn add_instructions(&self, params: &mut Value, text: &str) {
        let content = json!([{ "type": "text", "text": text }]);
        params["systemPrompt"] = json!({ "mode": "append", "content": content });
    }

    /// The `_meta` of a session that is only opened to ask about the plan, so it starts without the user's own set-up.
    fn bare_session(&self) -> Option<Value>;

    /// Whether the agent goes on listing a session that never had a prompt.
    fn keeps_unused_sessions(&self) -> bool {
        false
    }

    /// How to start the agent for a session that only writes a text, with no tools and none of the user's own set-up, as
    /// far as the agent can leave them out. `own_servers` names the MCP servers in its own config.
    fn text_session(&self, own_servers: &[String]) -> TextSession;

    /// The meters of the plan in what the quota command printed. `None` when the text tells of none.
    fn quota_from_text(&self, text: &str) -> Option<Vec<MeterNews>>;

    /// The mode in which the agent asks before it acts.
    fn ask_first_mode(&self) -> &str;

    /// Whether a chat may run in this mode of the agent.
    fn offers_mode(&self, mode: &str) -> bool;

    /// The agent's modes that have a shared name.
    fn shared_modes(&self) -> &'static [AgentMode];

    /// Leaves the modes that a chat may run in, and adds the ones that the session does not list as modes.
    fn complete_modes(&self, modes: &mut Vec<OptionChoice>);

    /// What puts a session in a mode.
    fn mode_setting<'a>(&'a self, mode: &'a str) -> ModeSetting<'a>;

    /// What one line from the agent says. `sent` tells which request a reply belongs to.
    /// It must see each line once, in order, because a line may lean on an earlier one.
    fn translate(&self, line: &RawLine, sent: &SentRequests) -> Translated;

    /// Whether the agent takes a message into a turn that runs, by its reply to `initialize`.
    fn takes_messages(&self, initialized: &Value) -> bool;

    /// The request that hands a message to the turn that runs, as its method and its params. `translate` reads the answer.
    /// `None` for an agent that takes none.
    fn turn_message(&self, session_id: &str, content: Vec<Value>) -> Option<(&'static str, Value)>;

    /// Whether the agent keeps a message that comes while the user has a request to answer until it has finished what it
    /// is doing. Otherwise it takes that one too at its next step.
    fn keeps_messages_for_requests(&self) -> bool;

    /// Whether the line ends a turn that the agent started by itself.
    fn ends_late_turn(&self, line: &RawLine) -> bool;

    /// Whether the agent marks the end of a turn it started by itself. If not, such a turn ends after a silence.
    fn marks_late_turn_end(&self) -> bool;

    /// Whether the error in a reply to `session/resume` means that the session no longer exists.
    fn session_is_gone(&self, error: &Value) -> bool;

    /// How to find out whether another program has one of the agent's sessions open.
    fn open_check(&self) -> OpenCheck;

    /// The processes that have the session open, in what the program of `OpenCheck::List` printed. `None` when the text
    /// can't be understood.
    fn holders(&self, text: &str, session_id: &str) -> Option<Vec<Holder>>;

    /// Whether the program at this path is the agent's own.
    fn is_own_program(&self, path: &str) -> bool;

    /// The options that `session/options` gives as they were at the last reply of a stored session. Empty for an agent that
    /// does not know the request, or gives its default there.
    fn told_options(&self) -> &'static [OptionKind];

    /// Whether the error in a reply to `session/resume` means that another program has the session open.
    fn session_is_open_elsewhere(&self, error: &Value) -> bool;

    /// Whether a history has this text as a prompt where a turn was cancelled.
    fn marks_cancel(&self, prompt: &str) -> bool;

    /// Whether a history has this text as a reply that the model never gave.
    fn fills_gap(&self, reply: &str) -> bool;

    /// Where the user's own skills are, as paths from the home folder. Each skill is a folder there. Empty for an agent
    /// that tells by itself which commands are the user's skills.
    fn skill_folders(&self) -> &[&'static str];

    /// Where the user's own set-up of the agent is. `None` for an agent of which nothing is known.
    fn setup_files(&self) -> Option<SetupFiles>;

    /// The files that can make this agent run something without asking, as paths from the working folder.
    fn trust_files(&self) -> &[&'static str];

    /// What one of `trust_files` makes the agent run. `None` when the text can't be understood.
    fn folder_runs(&self, text: &str) -> Option<Vec<(RunKind, String)>>;

    /// The files that name the MCP servers the agent has by itself.
    fn server_files(&self) -> ServerFiles;

    /// The servers that one of `server_files` names for a chat in the first of `folders`. The others are the folders
    /// above it that count. `None` when the text can't be understood.
    fn own_servers(&self, text: &str, folders: &[String]) -> Option<Vec<OwnServer>>;

    /// The user's servers in the file `in_home` of `server_files`, in full. `environment` has the variables that the file
    /// can name. `None` when the text can't be understood.
    fn user_servers(
        &self,
        text: &str,
        environment: &HashMap<String, String>,
    ) -> Option<Vec<UserServer>>;

    /// The tool of an MCP server that a call was to. `None` for a call to another tool.
    fn server_call(&self, call: &StoredCall) -> Option<ServerCall>;
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AgentCommand {
    pub program: String,
    pub arguments: Vec<String>,
    pub environment: BTreeMap<String, String>,
}

/// How to find out whether another program has a session open.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OpenCheck {
    /// The program prints the sessions that are open. `Agent::holders` reads the text.
    List {
        program: &'static str,
        arguments: &'static [&'static str],
    },
    /// The agent refuses to resume a session that is open elsewhere, and keeps others out of one that it has open.
    Resume,
    /// Nothing tells which session a process of this program has open, so `ForeignProcess::may_hold` decides.
    Processes {
        program: &'static str,
        /// The arguments of a process that can have any session open.
        shared: &'static [&'static str],
    },
    /// Nothing tells, so every session counts as open.
    None,
}

/// A process that has a session open, as the agent lists it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Holder {
    pub process: i32,
    /// When it opened the session, in UTC milliseconds.
    pub opened_at: Option<i64>,
    /// Whether the agent says that no turn runs in it. False when it does not say.
    pub is_idle: bool,
}

/// A process of the agent's own program that jdesk did not start.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ForeignProcess {
    /// Its working folder. `None` when that can't be read.
    pub folder: Option<String>,
    pub arguments: Vec<String>,
}

impl ForeignProcess {
    /// Whether it may have the session open. `shared` are the arguments of a process that can have any session open.
    pub fn may_hold(&self, session_id: &str, folder: &str, shared: &[&str]) -> bool {
        let has_folder = self.folder.as_deref().is_none_or(|own| own == folder);
        let names_session = |argument: &String| argument.contains(session_id);
        let is_shared = |argument: &String| shared.contains(&argument.as_str());
        has_folder
            || self.arguments.iter().any(names_session)
            || self.arguments.iter().any(is_shared)
    }
}

/// How an agent is started when it only has to write a text.
#[derive(Debug, Clone, PartialEq)]
pub struct TextSession {
    pub command: AgentCommand,
    /// The `_meta` of its `session/new`.
    pub meta: Option<Value>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SignIn {
    Ready,
    Needed,
    /// The agent can't tell. A sign-in that is missing shows when the session is opened.
    Unknown,
}

/// An `authenticate` request that uses the sign-in the agent has stored.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SignInCall {
    pub method_id: &'static str,
    /// How long the reply may take. With none by then, or with an error, the user has to sign in again.
    pub time_limit: Duration,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Account {
    /// The plan's name, such as "Claude Pro".
    pub plan: Option<String>,
}

/// An inconclusive status leaves a known plan in place.
pub fn account_from_status(status: &Value) -> Option<Account> {
    let plan = status["accounts"]
        .as_array()
        .and_then(|accounts| accounts.iter().find(|account| account["active"] == true))
        .and_then(|account| account["label"].as_str())
        .map(str::to_string);
    (plan.is_some() || status["state"] == "unauthenticated").then_some(Account { plan })
}

/// What is sent to put a session in a mode.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ModeSetting<'a> {
    /// The agent's own ID of the mode.
    pub mode: &'a str,
    /// The ID and the value of a config option that belongs to the mode.
    pub option: Option<(&'static str, &'static str)>,
}

/// What a line from an agent says.
#[derive(Debug, Clone, PartialEq)]
pub enum Translated {
    /// Nothing the record keeps. The trace has the line.
    Nothing,
    Update(Vec<Change>),
    Request(Box<NewRequest>),
    PromptEnded {
        /// What the end of the turn says of the turn's rows.
        changes: Vec<Change>,
        end: PromptEnd,
    },
    /// The answer to a request that `Agent::turn_message` made.
    MessageAnswered {
        prompt_id: String,
        /// Whether the turn gets the message.
        is_accepted: bool,
    },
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
    if let Some(account) = agent.account(line) {
        events.push(Event::Update {
            process,
            line: place.clone(),
            changes: vec![Change::Account(account)],
        });
    }
    match agent.translate(line, sent) {
        Translated::Nothing => {}
        Translated::Update(mut changes) => {
            for change in &mut changes {
                if let Change::Options(options) = change {
                    agent.complete_modes(&mut options.modes);
                }
            }
            events.push(Event::Update {
                process,
                line: place,
                changes,
            });
        }
        Translated::Request(mut request) => {
            request.server_call = request.tool_call.as_ref().and_then(|call| {
                agent.server_call(&StoredCall {
                    title: call.title.clone().unwrap_or_default(),
                    extra: call.extra.clone(),
                })
            });
            // Only jdesk itself says it.
            request.extra.remove(ALLOWED_BY);
            events.push(Event::RequestReceived {
                process,
                line: place,
                request,
            });
        }
        Translated::PromptEnded { changes, mut end } => {
            if end.extra.get("error").is_some_and(asks_for_sign_in) {
                end.error = Some(sign_in_text(agent));
            }
            if !changes.is_empty() {
                events.push(Event::Update {
                    process,
                    line: place.clone(),
                    changes,
                });
            }
            events.push(Event::TurnEnded {
                process,
                line: place,
                end,
            });
        }
        Translated::MessageAnswered {
            prompt_id,
            is_accepted,
        } => events.push(Event::MessageAnswered {
            process,
            line: place,
            prompt_id,
            is_accepted,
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

/// Whether an error from the agent says that the user has to sign in first.
pub fn asks_for_sign_in(error: &Value) -> bool {
    const AUTH_REQUIRED: i64 = -32000;
    error["code"] == AUTH_REQUIRED
}

/// What the user reads on a chat whose agent is not signed in.
pub fn sign_in_text(agent: &dyn Agent) -> String {
    format!(
        "{} is not signed in. Run `{}` in a terminal, then try again.",
        agent.kind().title(),
        agent.sign_in_command()
    )
}

/// An agent that uses nothing beyond standard ACP. The three real ones are built on it.
#[derive(Debug, Clone)]
pub struct StandardAgent {
    pub kind: AgentKind,
    pub command: AgentCommand,
    pub sign_in_command: &'static str,
    pub trust_files: Vec<&'static str>,
    pub server_files: ServerFiles,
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

    fn sign_in_call(&self) -> Option<SignInCall> {
        None
    }

    fn sign_in_command(&self) -> &str {
        self.sign_in_command
    }

    fn account(&self, line: &RawLine) -> Option<Account> {
        if line.message["method"] != "auth/status_update" {
            return None;
        }
        account_from_status(&line.message["params"])
    }

    fn quota_command(&self) -> Option<&str> {
        None
    }

    fn answers_quota_status(&self) -> bool {
        false
    }

    fn bare_session(&self) -> Option<Value> {
        None
    }

    fn text_session(&self, _own_servers: &[String]) -> TextSession {
        TextSession {
            command: self.command(),
            meta: self.bare_session(),
        }
    }

    fn quota_from_text(&self, _text: &str) -> Option<Vec<MeterNews>> {
        None
    }

    fn ask_first_mode(&self) -> &str {
        "default"
    }

    fn offers_mode(&self, _mode: &str) -> bool {
        true
    }

    fn shared_modes(&self) -> &'static [AgentMode] {
        &[]
    }

    fn complete_modes(&self, _modes: &mut Vec<OptionChoice>) {}

    fn mode_setting<'a>(&'a self, mode: &'a str) -> ModeSetting<'a> {
        ModeSetting { mode, option: None }
    }

    fn translate(&self, line: &RawLine, sent: &SentRequests) -> Translated {
        translate_standard(line, sent)
    }

    fn takes_messages(&self, _initialized: &Value) -> bool {
        false
    }

    fn turn_message(
        &self,
        _session_id: &str,
        _content: Vec<Value>,
    ) -> Option<(&'static str, Value)> {
        None
    }

    fn keeps_messages_for_requests(&self) -> bool {
        false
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

    fn open_check(&self) -> OpenCheck {
        OpenCheck::None
    }

    fn holders(&self, _text: &str, _session_id: &str) -> Option<Vec<Holder>> {
        None
    }

    fn is_own_program(&self, _path: &str) -> bool {
        false
    }

    fn told_options(&self) -> &'static [OptionKind] {
        &[]
    }

    fn session_is_open_elsewhere(&self, _error: &Value) -> bool {
        false
    }

    fn marks_cancel(&self, _prompt: &str) -> bool {
        false
    }

    fn fills_gap(&self, _reply: &str) -> bool {
        false
    }

    fn skill_folders(&self) -> &[&'static str] {
        &[]
    }

    fn setup_files(&self) -> Option<SetupFiles> {
        None
    }

    fn trust_files(&self) -> &[&'static str] {
        &self.trust_files
    }

    fn folder_runs(&self, text: &str) -> Option<Vec<(RunKind, String)>> {
        runs_in_json(text)
    }

    fn server_files(&self) -> ServerFiles {
        self.server_files
    }

    fn own_servers(&self, text: &str, folders: &[String]) -> Option<Vec<OwnServer>> {
        own_servers_in_json(text, folders)
    }

    fn user_servers(
        &self,
        text: &str,
        environment: &HashMap<String, String>,
    ) -> Option<Vec<UserServer>> {
        user_servers_in_json(text, environment)
    }

    fn server_call(&self, _call: &StoredCall) -> Option<ServerCall> {
        None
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
            sign_in_command: "made-up login",
            trust_files: Vec::new(),
            server_files: ServerFiles {
                in_home: ".made-up.json",
                in_folder: ".made-up/servers.json",
            },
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
    fn a_prompt_that_needs_a_sign_in_names_the_command_for_it() {
        let mut sent = SentRequests::default();
        sent.note_sent("{\"id\":4,\"method\":\"session/prompt\"}");
        let place = LinePlace {
            segment_id: "segment".to_string(),
            number: 1,
        };
        let reply =
            "{\"id\":4,\"error\":{\"code\":-32000,\"message\":\"Authentication required\"}}";
        let events = read_line(&agent(), &RawLine::new(place, reply), &mut sent, 2);
        let [Event::TurnEnded { end, .. }] = events.as_slice() else {
            panic!("not one end: {events:?}");
        };
        assert!(end.error.as_ref().unwrap().contains("`made-up login`"));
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
