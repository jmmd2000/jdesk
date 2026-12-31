//! Starts an agent and opens the chat's session in it.

use std::collections::HashMap;
use std::io;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use agent_client_protocol::v1::{ConnectionTo, Responder};
use agent_client_protocol::{
    Agent as AgentRole, Client, Error, Lines, UntypedMessage, is_incoming_transport_closed,
    on_receive_notification, on_receive_request,
};
use futures_channel::mpsc::{UnboundedReceiver, UnboundedSender, unbounded};
use futures_util::{SinkExt, StreamExt};
use jdesk_core::agent::{Agent, SignIn, asks_for_sign_in, sign_in_text};
use jdesk_core::chat::{Clocks, Event, StartOptions};
use jdesk_core::options::{ChosenOptions, OptionKind, chosen_options, option_id, session_options};
use jdesk_core::record::{Patch, Segment, Table};
use jdesk_core::translate::error_text;
use jdesk_store::{DataFolder, Trace, TraceFiles};
use serde_json::{Map, Value, json};
use tokio::process::{ChildStderr, ChildStdin, ChildStdout};
use tokio::sync::{mpsc, oneshot};
use tokio::task::JoinHandle;
use tokio::time::{sleep, timeout};

use super::answers::Answers;
use super::connection::{Connection, ask, option_ids};
use super::line_log::LineLog;
use super::process::{self, AgentProcess, ExitWatch, LineReader};
use crate::clock;
use crate::error::HelperError;
use crate::random;
use crate::writer::Writer;

const PROTOCOL_VERSION: i64 = 1;
/// How long an agent that has closed its output may take to exit.
const EXIT_LIMIT: Duration = Duration::from_secs(2);
/// How long the unread lines of an agent that has ended may take to reach the trace.
const HEAR_OUT_LIMIT: Duration = Duration::from_secs(3);

/// What an agent's process is started with.
pub struct Start {
    pub agent: Arc<dyn Agent>,
    pub process: u32,
    pub environment: HashMap<String, String>,
    /// The chat's working folder.
    pub folder: PathBuf,
    /// Where the agent may put files for the user to look at.
    pub artefacts: PathBuf,
    pub scope: String,
    pub options: StartOptions,
    /// The chat's newest segment.
    pub segment: Segment,
    /// The version of the engine that the agent's adapter carries.
    pub engine_version: Option<String>,
    pub lines: Arc<LineLog>,
    pub data: DataFolder,
    pub writer: Writer,
    pub news: mpsc::Sender<FromAgent>,
}

/// An agent that has been started.
pub struct RunningAgent {
    process: AgentProcess,
    /// Ends once the agent has ended and all it said has been passed on.
    listening: JoinHandle<()>,
}

/// What a chat hears from its agent's connection, in the order it happened.
pub enum FromAgent {
    Event(Event),
    /// An event that a line of the agent made, with the time of the line.
    Heard(Event, Clocks),
    /// The agent's session is gone, so what follows belongs to a new segment.
    NewSegment {
        process: u32,
        id: String,
    },
    /// Comes just before `AgentReady`.
    Opened {
        process: u32,
        connection: Connection,
    },
}

/// Why a session did not open. The text is shown in the chat.
#[derive(Debug, thiserror::Error)]
enum StartError {
    #[error("The agent speaks version {0} of ACP, and jdesk speaks version {PROTOCOL_VERSION}.")]
    WrongProtocol(Value),
    /// The text names the command that signs in.
    #[error("{0}")]
    NotSignedIn(String),
    #[error("The agent refused {what}: {reason}")]
    Refused { what: String, reason: String },
    #[error("The agent has no setting for the {0}.")]
    NoSuchSetting(&'static str),
    #[error("jdesk could not start the agent: {0}")]
    Helper(#[from] HelperError),
    /// The agent's exit comes as an event of its own, with the reason.
    #[error("The agent closed its output.")]
    Closed,
}

/// Starts the agent, and tasks that carry what passes between it and the chat. All news of it comes through
/// `start.news`. `None` when there is no process.
pub fn start(start: Start) -> Option<RunningAgent> {
    let start = Arc::new(start);
    let started = process::start(
        &start.agent.command(),
        start.environment.clone(),
        &start.folder,
        &start.scope,
    );
    let mut child = match started {
        Ok(child) => child,
        Err(error) => {
            tokio::spawn(async move { start.tell_failure(&StartError::Helper(error)).await });
            return None;
        }
    };
    let (Some(input), Some(output), Some(errors)) =
        (child.stdin.take(), child.stdout.take(), child.stderr.take())
    else {
        return None;
    };

    let process_id = child.id();
    let process = AgentProcess::hold(child);
    let answers = Arc::new(Answers::default());
    let (to_client, from_agent) = unbounded();
    let (from_client, to_agent) = unbounded::<String>();
    let transport = Lines::new(from_client.sink_map_err(io::Error::other), from_agent);
    tokio::spawn(write_input(input, to_agent, Arc::clone(&start.lines)));
    let reading = tokio::spawn(read_output(
        output,
        to_client,
        process.exit(),
        Arc::clone(&start),
        Arc::clone(&answers),
    ));
    let reading_errors = tokio::spawn(read_errors(
        errors,
        process.exit(),
        Arc::clone(&start.lines),
    ));
    tokio::spawn(connect(transport, Arc::clone(&start), answers, process_id));
    let listening = tokio::spawn(tell_exit(start, process.exit(), reading, reading_errors));
    Some(RunningAgent { process, listening })
}

/// Tells of the agent's exit, after everything it said.
async fn tell_exit(
    start: Arc<Start>,
    mut exit: ExitWatch,
    reading: JoinHandle<()>,
    mut reading_errors: JoinHandle<()>,
) {
    let _ = reading.await;
    // An agent that can't be heard any more counts as gone, whether or not it exits.
    let code = match timeout(EXIT_LIMIT, exit.wait()).await {
        Ok(ended) => {
            let _ = (&mut reading_errors).await;
            ended.code
        }
        Err(_) => None,
    };
    let process = start.process;
    start.tell(Event::AgentExited { process, code }).await;
    if !reading_errors.is_finished() {
        let _ = reading_errors.await;
    }
}

impl RunningAgent {
    /// Kills the agent's own process, if it still runs, and waits until it is gone. Gives whether it was ended with
    /// SIGKILL.
    pub async fn end(&mut self) -> bool {
        self.process.end().await
    }

    /// Waits until every line of an agent that has ended is in the trace. Gives false when that takes too long.
    /// The chat needs none of the news that comes meanwhile, but without room for it the reader would stand still.
    pub async fn hear_out(mut self, news: &mut mpsc::Receiver<FromAgent>) -> bool {
        let too_long = sleep(HEAR_OUT_LIMIT);
        tokio::pin!(too_long);
        loop {
            tokio::select! {
                heard = &mut self.listening => return heard.is_ok(),
                Some(_) = news.recv() => {}
                () = &mut too_long => return false,
            }
        }
    }
}

async fn write_input(
    mut input: ChildStdin,
    mut to_agent: UnboundedReceiver<String>,
    lines: Arc<LineLog>,
) {
    while let Some(line) = to_agent.next().await {
        lines.sent(&line);
        if process::write_line(&mut input, &line).await.is_err() {
            return;
        }
    }
}

async fn read_output(
    output: ChildStdout,
    to_client: UnboundedSender<io::Result<String>>,
    exit: ExitWatch,
    start: Arc<Start>,
    answers: Arc<Answers>,
) {
    let mut reader = LineReader::new(output, exit);
    while let Some(text) = reader.next().await {
        let agent = start.agent.as_ref();
        let at = clock::now();
        let events = start.lines.heard(&text, at, agent, start.process);
        for event in &events {
            if let Event::RequestReceived { request, .. } = event {
                answers.expect(&request.request_id);
            }
        }
        for event in events {
            // The chat is gone only when the helper stops.
            let _ = start.news.send(FromAgent::Heard(event, at)).await;
        }
        // An agent may print something that is no message. The crate would answer it with an error.
        if serde_json::from_str::<Map<String, Value>>(&text).is_ok() {
            // Fails once the input is closed. The lines after that still count.
            let _ = to_client.unbounded_send(Ok(text));
        }
    }
}

async fn read_errors(errors: ChildStderr, exit: ExitWatch, lines: Arc<LineLog>) {
    let mut reader = LineReader::new(errors, exit);
    while let Some(text) = reader.next().await {
        lines.note_error(&text);
    }
}

/// Runs the crate's client until the chat drops the `Connection`.
async fn connect(
    transport: Lines<
        impl futures_util::Sink<String, Error = io::Error> + Send + 'static,
        UnboundedReceiver<io::Result<String>>,
    >,
    start: Arc<Start>,
    answers: Arc<Answers>,
    process_id: Option<u32>,
) {
    let answers_to_send = Arc::clone(&answers);
    let client = Client
        .v1()
        .name("jdesk")
        .on_receive_request(
            async move |request: UntypedMessage,
                        responder: Responder,
                        connection: ConnectionTo<AgentRole>| {
                let answers = Arc::clone(&answers_to_send);
                let request_id = json!(responder.raw_id());
                let Some(answer) = answers.receiver(&request_id) else {
                    let error = Error::method_not_found().data(json!(request.method()));
                    return responder.respond_with_error(error);
                };
                connection.spawn(async move {
                    let answer = answer.await;
                    answers.forget(&request_id);
                    match answer {
                        Ok(answer) => responder.respond(answer),
                        Err(_) => responder.respond_with_internal_error("the chat has stopped"),
                    }
                })
            },
            on_receive_request!(),
        )
        .on_receive_notification(
            // The raw line has told the chat already.
            async |_: UntypedMessage, _: ConnectionTo<AgentRole>| Ok(()),
            on_receive_notification!(),
        );

    let session = start.clone();
    let result = client
        .connect_with(transport, async move |client: ConnectionTo<AgentRole>| {
            let (session_id, config) = match session.open_session(&client).await {
                Ok(opened) => opened,
                Err(StartError::Closed) => return Ok(()),
                Err(error) => {
                    session.tell_failure(&error).await;
                    return Ok(());
                }
            };
            let (keep_open, closed) = oneshot::channel();
            let connection = Connection {
                client,
                session_id,
                answers,
                option_ids: option_ids(&config),
                process_id,
                _keep_open: keep_open,
            };
            let process = session.process;
            let opened = FromAgent::Opened {
                process,
                connection,
            };
            let _ = session.news.send(opened).await;
            session.tell(Event::AgentReady { process }).await;
            let _ = closed.await;
            Ok(())
        })
        .await;
    if let Err(error) = result {
        // The agent's exit or the start's time limit ends the chat's turn. This says why.
        let text = format!("the connection failed: {error}");
        start.lines.note_error(&text);
    }
}

impl Start {
    /// The chat is gone only when the helper stops.
    async fn tell(&self, event: Event) {
        let _ = self.news.send(FromAgent::Event(event)).await;
    }

    async fn tell_failure(&self, error: &StartError) {
        self.tell(Event::AgentFailed {
            process: self.process,
            reason: error.to_string(),
        })
        .await;
    }

    /// For use with `map_err`. `what` is what was asked of the agent.
    fn refused(&self, what: impl Into<String>) -> impl FnOnce(Error) -> StartError {
        let what = what.into();
        move |error| {
            if is_incoming_transport_closed(&error) {
                return StartError::Closed;
            }
            let error = error_value(&error);
            if asks_for_sign_in(&error) {
                return self.not_signed_in();
            }
            let reason = error_text(&error);
            StartError::Refused { what, reason }
        }
    }

    fn not_signed_in(&self) -> StartError {
        StartError::NotSignedIn(sign_in_text(self.agent.as_ref()))
    }

    /// Fails when the user has to sign in first. It never starts a new sign-in.
    async fn sign_in(&self, client: &ConnectionTo<AgentRole>) -> Result<(), StartError> {
        let status = ask(client, "auth/status", json!({})).await.ok();
        if self.agent.sign_in(status.as_ref()) == SignIn::Needed {
            return Err(self.not_signed_in());
        }
        let Some(call) = self.agent.sign_in_call() else {
            return Ok(());
        };
        let params = json!({ "methodId": call.method_id });
        match timeout(call.time_limit, ask(client, "authenticate", params)).await {
            Ok(Ok(_)) => Ok(()),
            Ok(Err(error)) if is_incoming_transport_closed(&error) => Err(StartError::Closed),
            Ok(Err(_)) | Err(_) => Err(self.not_signed_in()),
        }
    }

    /// Opens the session with the chat's settings. Gives its ID and its config options.
    async fn open_session(
        &self,
        client: &ConnectionTo<AgentRole>,
    ) -> Result<(String, Value), StartError> {
        let version = self.initialize(client).await?;
        self.sign_in(client).await?;

        let mut segment_id = self.segment.id.clone();
        let resumed = match &self.segment.session_id {
            Some(session_id) => {
                let resumed = self.resume(client, session_id).await?;
                if resumed.is_none() {
                    segment_id = self.start_segment().await?;
                }
                resumed
            }
            None => None,
        };
        let session = match resumed {
            Some(session) => session,
            None => ask(client, "session/new", self.session_params())
                .await
                .map_err(self.refused("to open a session"))?,
        };
        let session_id = match (&session["sessionId"], &self.segment.session_id) {
            (Value::String(id), _) | (_, Some(id)) => id.clone(),
            _ => {
                return Err(StartError::Refused {
                    what: "to open a session".to_string(),
                    reason: "it gave no session ID".to_string(),
                });
            }
        };
        let fields = json!({
            "session_id": session_id,
            "adapter_version": version,
            "engine_version": self.engine_version,
        });
        self.write_segment(&segment_id, fields).await?;
        let config = self.apply_options(client, &session_id, &session).await?;
        let chosen = ChosenOptions {
            mode: Some(self.options.mode.clone()),
            ..chosen_options(&config)
        };
        self.write_row(Table::Chat, &self.segment.chat_id, json!(chosen))
            .await?;
        Ok((session_id, config))
    }

    /// Says hello and gives the version of the agent's adapter.
    async fn initialize(
        &self,
        client: &ConnectionTo<AgentRole>,
    ) -> Result<Option<String>, StartError> {
        let params = json!({
            "protocolVersion": PROTOCOL_VERSION,
            "clientInfo": { "name": "jdesk", "version": env!("CARGO_PKG_VERSION") },
            "clientCapabilities": self.agent.client_capabilities(),
        });
        let reply = ask(client, "initialize", params)
            .await
            .map_err(self.refused("to start"))?;
        if reply["protocolVersion"] != PROTOCOL_VERSION {
            return Err(StartError::WrongProtocol(reply["protocolVersion"].clone()));
        }
        let info = &reply["agentInfo"];
        let version = info["version"].as_str();
        if let (Some(name), Some(version)) = (info["name"].as_str(), version) {
            self.lines.set_adapter(format!("{name}@{version}"));
        }
        Ok(version.map(str::to_string))
    }

    fn session_params(&self) -> Value {
        json!({
            "cwd": self.folder,
            "mcpServers": [],
            "additionalDirectories": [self.artefacts],
        })
    }

    /// Opens the session of an earlier process again. `None` when the agent no longer has it.
    async fn resume(
        &self,
        client: &ConnectionTo<AgentRole>,
        session_id: &str,
    ) -> Result<Option<Value>, StartError> {
        let mut params = self.session_params();
        params["sessionId"] = json!(session_id);
        match ask(client, "session/resume", params).await {
            Ok(session) => Ok(Some(session)),
            // An agent may take any error for a missing session. One that has stopped still has it.
            Err(error)
                if self.agent.session_is_gone(&error_value(&error))
                    && self.answers(client).await =>
            {
                Ok(None)
            }
            Err(error) => Err(self.refused("to open the session again")(error)),
        }
    }

    /// Whether the agent still runs. Any reply will do, also one that says that there is no such method.
    async fn answers(&self, client: &ConnectionTo<AgentRole>) -> bool {
        match ask(client, "auth/status", json!({})).await {
            Ok(_) => true,
            Err(error) => !is_incoming_transport_closed(&error),
        }
    }

    /// Goes on in a new segment, because the session of the last one is gone. Gives the new segment's ID.
    async fn start_segment(&self) -> Result<String, StartError> {
        let id = random::uuid()?;
        let files = TraceFiles::new(&self.data, &self.segment.chat_id, &id);
        let trace =
            Trace::open(&files, &self.agent.command().program, 0, 0).map_err(HelperError::Store)?;
        let now = clock::now_milliseconds();
        // The row comes before the first line that is about it.
        let fields = json!({
            "chat_id": self.segment.chat_id,
            "position": self.segment.position + 1,
            "agent": self.segment.agent,
            "source": "live",
            "started_at": now,
            "handover_pending": true,
        });
        self.write_segment(&id, fields).await?;
        let news = FromAgent::NewSegment {
            process: self.process,
            id: id.clone(),
        };
        let _ = self.news.send(news).await;
        let next_line = self.lines.move_to(id.clone(), trace);
        let fields = json!({ "ended_at": now, "next_line": next_line.unwrap_or(0) });
        self.write_segment(&self.segment.id, fields).await?;
        Ok(id)
    }

    /// Sets what the chat asks for, and gives the session's config options after that.
    /// An agent that refuses the mode or the model has failed to start, so that no prompt goes out under another.
    async fn apply_options(
        &self,
        client: &ConnectionTo<AgentRole>,
        session_id: &str,
        session: &Value,
    ) -> Result<Value, StartError> {
        let mode = &self.options.mode;
        let params = json!({ "sessionId": session_id, "modeId": mode });
        ask(client, "session/set_mode", params)
            .await
            .map_err(self.refused(format!("the mode {mode}")))?;

        let mut config = session["configOptions"].clone();
        for (option, value) in [
            (OptionKind::Model, &self.options.model),
            (OptionKind::Effort, &self.options.effort),
        ] {
            let Some(value) = value else {
                continue;
            };
            let offered = session_options(&config);
            let is_offered = offered
                .choices(option)
                .iter()
                .any(|choice| choice.value == *value);
            if option == OptionKind::Effort && !is_offered {
                // The level was chosen for another model. This one keeps its own.
                continue;
            }
            let name = option.name();
            let id = option_id(&config, option).ok_or(StartError::NoSuchSetting(name))?;
            let params = json!({ "sessionId": session_id, "configId": id, "value": value });
            let reply = ask(client, "session/set_config_option", params)
                .await
                .map_err(self.refused(format!("the {name} {value}")))?;
            if reply["configOptions"].is_array() {
                config = reply["configOptions"].clone();
            }
        }
        Ok(config)
    }

    async fn write_segment(&self, id: &str, fields: Value) -> Result<(), StartError> {
        self.write_row(Table::Segment, id, fields).await
    }

    async fn write_row(&self, table: Table, id: &str, fields: Value) -> Result<(), StartError> {
        let Value::Object(fields) = fields else {
            return Ok(());
        };
        let patch = Patch {
            table,
            id: id.to_string(),
            fields,
        };
        self.writer.write(vec![patch]).await?;
        Ok(())
    }
}

fn error_value(error: &Error) -> Value {
    serde_json::to_value(error).unwrap_or_default()
}
