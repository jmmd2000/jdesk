//! An agent for tests. It speaks ACP on its standard input and output, and does what a script file says. Its argument is
//! the name of the agent that it stands for.
//!
//! The script is `fake-agent.json` in the working folder. With none there, it is the one in the folder that
//! `FAKE_AGENT_HOME` names. With none there either, the agent knows no prompt. That folder also gets four files:
//! `prompts.txt`, with a line for each prompt that comes, `asked.txt`, with the whole of each prompt, what was chosen for
//! it and the `_meta` of its session, as a line of JSON, `sessions.txt`, with a line for each session that is opened, and
//! `servers.txt`, with the working folder and the MCP servers that came with each session, as a line of JSON.

mod own_server;
mod script;

use std::collections::HashMap;
use std::error::Error;
use std::fs;
use std::io::{self, BufRead, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};
use std::sync::{Arc, Condvar, Mutex, PoisonError};
use std::thread;
use std::time::Duration;

use serde_json::{Value, json};

use crate::script::{Messages, Script, Session, Step};

const SCRIPT_FILE: &str = "fake-agent.json";
const INVALID_REQUEST: i64 = -32600;
const AUTH_REQUIRED: i64 = -32000;
const METHOD_NOT_FOUND: i64 = -32601;
const RESOURCE_NOT_FOUND: i64 = -32002;

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("fake-agent: {error}");
            ExitCode::FAILURE
        }
    }
}

fn run() -> Result<(), Box<dyn Error>> {
    let script = read_script()?;
    let agent = Arc::new(Agent {
        name: std::env::args().nth(1).unwrap_or_default(),
        script,
        heard: Mutex::default(),
        news: Condvar::new(),
    });
    for line in io::stdin().lock().lines() {
        agent.hear(&serde_json::from_str(&line?)?);
    }
    if agent.script.ignores_closed_input {
        loop {
            thread::sleep(Duration::from_secs(60));
        }
    }
    Ok(())
}

fn read_script() -> Result<Script, Box<dyn Error>> {
    let home = PathBuf::from(std::env::var_os("FAKE_AGENT_HOME").unwrap_or_default());
    for file in [PathBuf::from(SCRIPT_FILE), home.join(SCRIPT_FILE)] {
        if file.exists() {
            return Ok(serde_json::from_str(&fs::read_to_string(file)?)?);
        }
    }
    Ok(Script::default())
}

struct Agent {
    /// The agent that it stands for.
    name: String,
    script: Script,
    heard: Mutex<Heard>,
    /// Wakes a prompt that waits for something in `heard`.
    news: Condvar,
}

/// What the client has said that a prompt may wait for.
#[derive(Default)]
struct Heard {
    is_cancelled: bool,
    is_prompted: bool,
    /// How many messages the turn has been given that no step has waited for.
    messages: usize,
    /// The answers to the agent's own requests, by ID.
    answers: HashMap<String, Value>,
    last_request: u64,
    /// What the client chose, by the option's ID.
    chosen: HashMap<String, Value>,
    /// The MCP servers that came with the session.
    servers: Value,
    /// What the agent knows of the session of another program that it has open.
    memory: Option<Vec<Value>>,
    /// Whether this process has loaded a session.
    has_loaded: bool,
    /// How many turns this process has added to it.
    turns: usize,
    /// The `_meta` that came with the session.
    meta: Value,
    /// The IDs of the subagents that it started in other agents.
    started: Vec<String>,
}

impl Agent {
    fn hear(self: &Arc<Self>, message: &Value) {
        let id = &message["id"];
        let params = &message["params"];
        let Some(method) = message["method"].as_str() else {
            self.heard(|heard| {
                heard
                    .answers
                    .insert(id.to_string(), message["result"].clone());
            });
            return;
        };
        if let Some(code) = self.script.exit_at_start {
            std::process::exit(code);
        }
        if matches!(method, "session/new" | "session/resume" | "session/fork") {
            let session_id = params["sessionId"].as_str().unwrap_or_default();
            add_line("sessions.txt", format!("{method} {session_id}").trim());
            let servers = &params["mcpServers"];
            let given = json!({ "folder": params["cwd"], "servers": servers });
            add_line("servers.txt", &given.to_string());
            self.heard(|heard| {
                heard.servers = servers.clone();
                heard.meta = params["_meta"].clone();
            });
        }
        match method {
            "initialize" => reply(
                id,
                &json!({
                    "protocolVersion": 1,
                    "agentInfo": { "name": "fake-agent", "version": env!("CARGO_PKG_VERSION") },
                    "agentCapabilities": {},
                    "_meta": {
                        "sessionRead": { "supported": self.reads_sessions() },
                        "steering": { "supported": self.script.messages.is_some() },
                    },
                }),
            ),
            "auth/status" => match &self.script.sign_in {
                Some(state) => {
                    let mut status = json!({ "state": state });
                    if let Some(plan) = &self.script.plan {
                        status["accounts"] = json!([{ "active": true, "label": plan }]);
                    }
                    reply(id, &status);
                }
                None => refuse(id, METHOD_NOT_FOUND, "Method not found"),
            },
            "authenticate" if self.script.refuses_sign_in => {
                refuse(id, INVALID_REQUEST, "The sign-in has expired");
            }
            "authenticate" => reply(id, &json!({})),
            "session/resume" if self.crashes_now() => std::process::exit(9),
            "session/resume" if self.script.forgets_sessions => {
                refuse(id, RESOURCE_NOT_FOUND, "Session not found");
            }
            "session/new" if self.script.refuses_sign_in => {
                refuse(id, AUTH_REQUIRED, "Authentication required");
            }
            "session/new" if self.script.refuses_sessions => {
                refuse(id, INVALID_REQUEST, &format!("Not these: {params}"));
            }
            "session/new" => {
                let mut session = self.options();
                session["sessionId"] = json!(format!("session-{}", std::process::id()));
                reply(id, &session);
                self.send_session_news(&session["sessionId"]);
            }
            "session/set_mode" if self.script.refuses_mode => {
                refuse(id, -32602, "There is no such mode");
            }
            "session/resume" if self.is_locked(params) => refuse_locked(id),
            "session/resume" => {
                let session = self.session_of(params);
                self.heard(|heard| heard.memory = session.map(|session| session.updates));
                reply(id, &self.options());
                self.send_session_news(&params["sessionId"]);
            }
            "session/set_config_option" if self.script.ignores_options => {}
            "session/set_config_option" => {
                let option = params["configId"].as_str().unwrap_or_default();
                let value = &params["value"];
                if !self.offers(option, value) {
                    refuse(id, -32602, "There is no such choice");
                    return;
                }
                self.choose(option, value);
                reply(id, &self.options());
            }
            "session/set_mode" => {
                self.choose("mode", &params["modeId"]);
                reply(id, &json!({}));
            }
            "session/list" if self.script.sessions.is_some() => self.list_sessions(id, params),
            "_session/read" if self.reads_sessions() => self.read_session(id, params),
            "session/load" if self.script.sessions.is_some() => self.load_session(id, params),
            "session/options" if self.script.sessions.is_some() => self.tell_options(id, params),
            "session/fork" if self.script.sessions.is_some() => self.fork_session(id, params),
            "session/close" => reply(id, &json!({})),
            "quota/status" => match &self.script.quota {
                Some(quota) => reply(id, quota),
                None => refuse(id, METHOD_NOT_FOUND, "Method not found"),
            },
            "session/cancel" => self.heard(|heard| heard.is_cancelled = true),
            "_session/steering" => self.take_message(id, params),
            "session/prompt" => self.start_prompt(id.clone(), params),
            _ => refuse(id, METHOD_NOT_FOUND, "Method not found"),
        }
    }

    fn take_message(&self, id: &Value, params: &Value) {
        note_prompts(params);
        let mut is_prompted = false;
        self.heard(|heard| is_prompted = heard.is_prompted);
        if self.script.messages != Some(Messages::Taken) {
            reply(id, &json!({ "outcome": "failed" }));
        } else if !is_prompted {
            reply(
                id,
                &json!({ "outcome": "promptRequired", "reason": "noRunningTurn" }),
            );
        } else {
            self.note_asked(params);
            reply(id, &json!({ "outcome": "injected" }));
            self.heard(|heard| heard.messages += 1);
        }
    }

    fn reads_sessions(&self) -> bool {
        self.script.reads_sessions.contains(&self.name)
    }

    /// The sessions as they are now, because another program goes on writing them.
    fn sessions(&self) -> Vec<Session> {
        let script = read_script().unwrap_or_else(|_| self.script.clone());
        let mut sessions = script.sessions.unwrap_or_default();
        sessions.retain(|session| session.agent == self.name);
        let mut has_loaded = false;
        self.heard(|heard| has_loaded = heard.has_loaded);
        if has_loaded {
            for session in &mut sessions {
                if let Some(later) = session.later.take() {
                    session.updated_at = later.updated_at;
                    session.updates.extend(later.updates);
                }
            }
        }
        sessions
    }

    /// Gives one session a page.
    fn list_sessions(&self, id: &Value, params: &Value) {
        let page: usize = params["cursor"].as_str().map_or(0, number);
        let sessions = self.sessions();
        let on_page: Vec<Value> = sessions
            .iter()
            .skip(page)
            .take(1)
            .map(|session| {
                json!({
                    "sessionId": session.id,
                    "cwd": session.folder,
                    "title": session.title,
                    "updatedAt": session.updated_at,
                })
            })
            .collect();
        let mut result = json!({ "sessions": on_page });
        if page + 1 < sessions.len() {
            result["nextCursor"] = json!((page + 1).to_string());
        }
        reply(id, &result);
    }

    /// `None` once the client is told that there is no such session.
    fn find_session(&self, id: &Value, params: &Value) -> Option<Session> {
        let found = self
            .sessions()
            .into_iter()
            .find(|session| params["sessionId"] == session.id && !session.is_gone);
        if found.is_none() {
            refuse(id, RESOURCE_NOT_FOUND, "Session not found");
        }
        found
    }

    fn session_of(&self, params: &Value) -> Option<Session> {
        let mut sessions = self.sessions().into_iter();
        sessions.find(|session| params["sessionId"] == session.id)
    }

    fn is_locked(&self, params: &Value) -> bool {
        self.session_of(params)
            .is_some_and(|session| session.is_locked)
    }

    /// In a session of another program, each message has an ID. It is the same as the turn runs and in the history, as with
    /// the real agents. A run of pieces of one kind is one message.
    fn with_message_ids(&self, mut steps: Vec<Step>) -> Vec<Step> {
        let mut turn = None;
        self.heard(|heard| turn = heard.memory.as_ref().map(|_| heard.turns + 1));
        let Some(turn) = turn else {
            return steps;
        };
        let mut number = 0;
        let mut last_kind = Value::Null;
        for step in &mut steps {
            let Step::Update(update) = step else {
                continue;
            };
            let kind = update["sessionUpdate"].clone();
            if kind != last_kind {
                number += 1;
            }
            let is_message = kind == "agent_message_chunk" || kind == "agent_thought_chunk";
            if is_message && update["messageId"].is_null() {
                update["messageId"] = json!(format!("said-{}-{turn}-{number}", std::process::id()));
            }
            last_kind = kind;
        }
        steps
    }

    /// Adds a turn that has ended to what the agent knows of the session, and saves that as the whole session.
    fn save_turn(&self, session_id: &Value, prompt: &Value, steps: &[Step]) {
        let mut memory = None;
        self.heard(|heard| {
            heard.turns += 1;
            let number = heard.turns;
            let Some(updates) = &mut heard.memory else {
                return;
            };
            for block in prompt.as_array().into_iter().flatten() {
                let id = format!("prompt-{}-{number}", std::process::id());
                updates.push(json!({ "sessionUpdate": "user_message_chunk", "messageId": id, "content": block }));
            }
            updates.extend(steps.iter().filter_map(|step| match step {
                Step::Update(update) => Some(update.clone()),
                _ => None,
            }));
            memory = Some(updates.clone());
        });
        if let Some(updates) = memory
            && let Err(error) = write_session(session_id, &updates)
        {
            eprintln!("fake-agent: could not save the session: {error}");
        }
    }

    fn read_session(&self, id: &Value, params: &Value) {
        let Some(session) = self.find_session(id, params) else {
            return;
        };
        add_line("reads.txt", &session.id);
        if let Some(home) = std::env::var_os("FAKE_AGENT_HOME") {
            let hold = PathBuf::from(home).join("hold-read");
            while hold.is_file() {
                thread::sleep(Duration::from_millis(20));
            }
        }
        if session.is_broken {
            refuse(id, -32603, "The history can't be read");
            return;
        }
        let cursor = params["replayFrom"]["cursorId"].as_str();
        let from = cursor.map_or(0, number);
        let is_known = !session.forgets_cursors && from <= session.updates.len();
        if cursor.is_some() && !is_known {
            refuse(id, -32602, "Unknown cursor");
            return;
        }
        for update in session.updates.iter().skip(from) {
            send_update(&params["sessionId"], update);
        }
        let cursor = session.updates.len().to_string();
        let update = json!({ "sessionUpdate": "cursor_update", "cursorId": cursor });
        send_update(&params["sessionId"], &update);
        reply(id, &json!({ "cursorId": cursor }));
    }

    /// Tells what the last reply of a session ran on, without opening the session.
    fn tell_options(&self, id: &Value, params: &Value) {
        let Some(session) = self.find_session(id, params) else {
            return;
        };
        let mut told = self.options();
        for option in told["configOptions"].as_array_mut().into_iter().flatten() {
            let value = match option["id"].as_str() {
                Some("model") => &session.model,
                Some("reasoning_effort") => &session.effort,
                _ => continue,
            };
            if let Some(value) = value {
                option["currentValue"] = json!(value);
            }
        }
        reply(id, &told);
    }

    fn load_session(&self, id: &Value, params: &Value) {
        if let Some(session) = self.find_session(id, params) {
            for update in &session.updates {
                send_update(&params["sessionId"], update);
            }
            self.heard(|heard| heard.has_loaded = true);
            reply(id, &self.options());
        }
    }

    fn fork_session(&self, id: &Value, params: &Value) {
        if let Some(session) = self.find_session(id, params) {
            let mut copy = self.options();
            copy["sessionId"] = json!(format!("copy-of-{}", session.id));
            reply(id, &copy);
        }
    }

    fn crashes_now(&self) -> bool {
        self.script.crashes_at_resume && Path::new("crash").exists()
    }

    fn choose(&self, option: &str, value: &Value) {
        self.heard(|heard| {
            heard.chosen.insert(option.to_string(), value.clone());
        });
    }

    /// The session's options with what is chosen now. The model `tiny` has no effort levels.
    fn options(&self) -> Value {
        let mut chosen = HashMap::new();
        self.heard(|heard| chosen.clone_from(&heard.chosen));
        let option = |id: &str, category: &str, values: &[&str]| {
            let choices: Vec<Value> = values
                .iter()
                .map(|value| json!({ "value": value, "name": value.to_uppercase() }))
                .collect();
            json!({
                "id": id,
                "name": id,
                "category": category,
                "type": "select",
                "currentValue": chosen.get(id).cloned().unwrap_or_else(|| json!(values[0])),
                "options": choices,
            })
        };
        let mut models = vec!["small", "large", "tiny"];
        models.extend(self.script.extra_model.as_deref());
        let mut options = vec![option("model", "model", &models)];
        if self.script.empty_models {
            options[0]["options"] = json!([]);
        }
        if let Some(recommended) = &self.script.recommended_effort
            && let Some(models) = options[0]["options"].as_array_mut()
            && let Some(large) = models.iter_mut().find(|model| model["value"] == "large")
        {
            large["_meta"] = json!({"jetbrains": {"air": {
                "version": 1,
                "reasoningEfforts": {"values": ["high", "max"], "recommended": recommended}
            }}});
        }
        if options[0]["currentValue"] != "tiny" {
            let is_large =
                options[0]["currentValue"] == "large" && self.script.recommended_effort.is_some();
            let levels = if is_large {
                &["high", "max"]
            } else {
                &["low", "high"]
            };
            let mut effort = option("reasoning_effort", "thought_level", levels);
            if is_large && !chosen.contains_key("reasoning_effort") {
                effort["currentValue"] = json!("max");
            }
            options.push(effort);
        }
        if options[0]["currentValue"] == "large"
            && let Some(recommended) = &self.script.recommended_effort
        {
            options[1]["_meta"] =
                json!({"jetbrains": {"air": {"version": 1, "recommendedValue": recommended}}});
        }
        options.push(option("mode", "mode", &["free", "default", "plan"]));
        options.push(option(
            "collaboration_mode",
            "collaboration_mode",
            &["default", "plan"],
        ));
        json!({ "configOptions": options })
    }

    fn offers(&self, id: &str, value: &Value) -> bool {
        let options = self.options();
        let options = options["configOptions"].as_array().into_iter().flatten();
        options
            .filter(|option| option["id"] == id)
            .flat_map(|option| option["options"].as_array().into_iter().flatten())
            .any(|choice| choice["value"] == *value)
    }

    fn send_session_news(&self, session_id: &Value) {
        if let Some(plan) = &self.script.plan {
            send(&json!({
                "jsonrpc": "2.0",
                "method": "auth/status_update",
                "params": { "state": "authenticated", "accounts": [{ "active": true, "label": plan }] },
            }));
        }
        if let Some(commands) = &self.script.commands {
            let update = json!({ "sessionUpdate": "available_commands_update", "availableCommands": commands });
            send_update(session_id, &update);
        }
    }

    fn heard(&self, note: impl FnOnce(&mut Heard)) {
        note(&mut self.heard.lock().unwrap_or_else(PoisonError::into_inner));
        self.news.notify_all();
    }

    /// Waits until `find` gives something.
    fn wait_for<Found>(&self, find: impl Fn(&mut Heard) -> Option<Found>) -> Found {
        let mut heard = self.heard.lock().unwrap_or_else(PoisonError::into_inner);
        loop {
            if let Some(found) = find(&mut heard) {
                return found;
            }
            heard = self
                .news
                .wait(heard)
                .unwrap_or_else(PoisonError::into_inner);
        }
    }

    /// Runs the prompt's steps on a thread, so that a cancel or an answer is heard while they run.
    fn start_prompt(self: &Arc<Self>, id: Value, params: &Value) {
        // A handover comes in a block of its own, before the prompt.
        let blocks = params["prompt"].as_array().into_iter().flatten();
        let mut texts = blocks.filter_map(|block| block["text"].as_str());
        let text = texts.find(|text| self.script.prompts.contains_key(*text));
        note_prompts(params);
        self.note_asked(params);
        let known = self.script.prompts.get(text.unwrap_or_default());
        let Some(steps) = known.or(self.script.other_prompts.as_ref()).cloned() else {
            refuse(&id, -32602, "The script has no such prompt");
            return;
        };
        self.heard(|heard| {
            heard.is_cancelled = false;
            heard.is_prompted = true;
        });
        let steps = self.with_message_ids(steps);
        let agent = Arc::clone(self);
        let (session_id, prompt) = (params["sessionId"].clone(), params["prompt"].clone());
        thread::spawn(move || {
            for step in &steps {
                if matches!(step, Step::End(_)) {
                    agent.save_turn(&session_id, &prompt, &steps);
                }
                agent.take(step, &id, &session_id);
            }
        });
    }

    fn note_asked(&self, params: &Value) {
        let mut asked = Value::Null;
        self.heard(|heard| {
            asked =
                json!({ "prompt": params["prompt"], "chosen": heard.chosen, "meta": heard.meta });
        });
        add_line("asked.txt", &asked.to_string());
    }

    fn take(&self, step: &Step, prompt_id: &Value, session_id: &Value) {
        match step {
            Step::Update(update) => send_update(session_id, update),
            Step::Notify { method, params } => {
                send(&json!({ "jsonrpc": "2.0", "method": method, "params": params }));
            }
            Step::Ask { method, params } => {
                let answer = self.ask(method, params, session_id);
                let text = format!("The answer is {answer}.");
                let content = json!({ "type": "text", "text": text });
                let update = json!({ "sessionUpdate": "agent_message_chunk", "content": content });
                send_update(session_id, &update);
            }
            Step::TellServers => self.tell_servers(session_id),
            Step::CallTool { tool, arguments } => self.call_tool(tool, arguments, session_id),
            Step::WriteArtefact { path, text } => write_artefact(path, text),
            Step::Wait(milliseconds) => thread::sleep(Duration::from_millis(*milliseconds)),
            Step::WaitForCancel => self.wait_for(|heard| heard.is_cancelled.then_some(())),
            Step::WaitForMessage => self.wait_for(|heard| {
                heard.messages = heard.messages.checked_sub(1)?;
                Some(())
            }),
            Step::LeaveRunning(seconds) => leave_running(*seconds),
            Step::End(result) => {
                self.heard(|heard| heard.is_prompted = false);
                reply(prompt_id, result);
            }
            Step::Fail(error) => {
                send(&json!({ "jsonrpc": "2.0", "id": prompt_id, "error": error }));
            }
            Step::Exit(code) => std::process::exit(*code),
        }
    }

    fn call_tool(&self, tool: &str, arguments: &Value, session_id: &Value) {
        let (mut servers, mut arguments) = (Value::Null, arguments.to_string());
        self.heard(|heard| {
            servers = heard.servers.clone();
            for (index, id) in heard.started.iter().enumerate() {
                arguments = arguments.replace(&format!("${}", index + 1), id);
            }
        });
        let answer = own_server::call(&servers, tool, &arguments)
            .unwrap_or_else(|error| format!("The call failed: {error}"));
        if let Some((_, rest)) = answer.split_once("Its ID is ")
            && let Some((id, _)) = rest.split_once('.')
        {
            self.heard(|heard| heard.started.push(id.to_string()));
        }
        let content = json!({ "type": "text", "text": answer });
        let message = json!({ "sessionUpdate": "agent_message_chunk", "messageId": answer, "content": content });
        send_update(session_id, &message);
    }

    fn tell_servers(&self, session_id: &Value) {
        let mut servers = Value::Null;
        self.heard(|heard| servers = heard.servers.clone());
        eprintln!("fake-agent: the servers are {servers}");
        let content = json!({ "type": "text", "text": format!("I have {servers}.") });
        let message = json!({ "sessionUpdate": "agent_message_chunk", "content": content });
        send_update(session_id, &message);
        let call = json!({
            "sessionUpdate": "tool_call",
            "toolCallId": "servers",
            "title": "List the servers",
            "kind": "execute",
            "status": "completed",
            "rawInput": { "command": format!("echo '{servers}'") },
            "rawOutput": servers,
        });
        send_update(session_id, &call);
    }

    fn ask(&self, method: &str, params: &Value, session_id: &Value) -> Value {
        let mut params = params.clone();
        params["sessionId"] = session_id.clone();
        let mut id = json!(null);
        self.heard(|heard| {
            heard.last_request += 1;
            id = json!(heard.last_request);
        });
        send(&json!({ "jsonrpc": "2.0", "id": id, "method": method, "params": params }));
        self.wait_for(|heard| heard.answers.remove(&id.to_string()))
    }
}

/// Changes the session in the script of the home folder.
fn write_session(session_id: &Value, updates: &[Value]) -> Result<(), Box<dyn Error>> {
    let home = PathBuf::from(std::env::var_os("FAKE_AGENT_HOME").unwrap_or_default());
    let file = home.join(SCRIPT_FILE);
    let mut script: Value = serde_json::from_str(&fs::read_to_string(&file)?)?;
    for session in script["sessions"].as_array_mut().into_iter().flatten() {
        if session["id"] == *session_id {
            session["updates"] = json!(updates);
        }
    }
    let new = home.join(format!("{}.json", std::process::id()));
    fs::write(&new, script.to_string())?;
    fs::rename(new, file)?;
    Ok(())
}

fn number(cursor: &str) -> usize {
    cursor.parse().unwrap_or_default()
}

/// A failure shows in the test that waits for the file.
fn write_artefact(path: &str, text: &str) {
    let folder = std::env::var_os("JDESK_ARTEFACTS").unwrap_or_default();
    let file = Path::new(&folder).join(path);
    let written = match file.parent() {
        Some(parent) => fs::create_dir_all(parent).and_then(|()| fs::write(&file, text)),
        None => fs::write(&file, text),
    };
    if let Err(error) = written {
        eprintln!("fake-agent: could not write {}: {error}", file.display());
    }
}

/// Adds the first line of each text of a prompt to the file, for a test that looks at what was sent.
fn note_prompts(params: &Value) {
    for block in params["prompt"].as_array().into_iter().flatten() {
        let first_line = block["text"].as_str().unwrap_or_default().lines().next();
        add_line("prompts.txt", first_line.unwrap_or_default());
    }
}

/// Adds a line to a file in the folder that `FAKE_AGENT_HOME` names. With no such folder there is no test that reads it.
fn add_line(file: &str, line: &str) {
    let Some(home) = std::env::var_os("FAKE_AGENT_HOME") else {
        return;
    };
    let file = Path::new(&home).join(file);
    let opened = fs::OpenOptions::new().create(true).append(true).open(file);
    if let Ok(mut file) = opened {
        // In one write, because several agents add to the file at the same time.
        let _ = file.write_all(format!("{line}\n").as_bytes());
    }
}

fn leave_running(seconds: u64) {
    // It must not hold the agent's own output open.
    let started = Command::new("sleep")
        .arg(seconds.to_string())
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn();
    if let Ok(mut child) = started {
        thread::spawn(move || child.wait());
    }
}

fn send_update(session_id: &Value, update: &Value) {
    let params = json!({ "sessionId": session_id, "update": update });
    send(&json!({ "jsonrpc": "2.0", "method": "session/update", "params": params }));
}

fn reply(id: &Value, result: &Value) {
    send(&json!({ "jsonrpc": "2.0", "id": id, "result": result }));
}

fn refuse_locked(id: &Value) {
    let error = json!({
        "code": INVALID_REQUEST,
        "message": "This session is in use by another client",
        "data": { "reason": "thread_active_writer" },
    });
    send(&json!({ "jsonrpc": "2.0", "id": id, "error": error }));
}

fn refuse(id: &Value, code: i64, message: &str) {
    let error = json!({ "code": code, "message": message });
    send(&json!({ "jsonrpc": "2.0", "id": id, "error": error }));
}

/// Fails only when the client has gone, and then there is nobody left to tell.
fn send(message: &Value) {
    let _ = writeln!(io::stdout().lock(), "{message}");
}
