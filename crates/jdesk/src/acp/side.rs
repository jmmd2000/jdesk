//! An agent that is asked something beside the chats, such as what it offers. It has a process of its own, and nothing
//! of it is traced.

use std::collections::HashMap;
use std::io;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use agent_client_protocol::v1::{ConnectionTo, Responder};
use agent_client_protocol::{
    Agent as AgentRole, Client, Error, Lines, UntypedMessage, on_receive_notification,
    on_receive_request,
};
use futures_channel::mpsc::{UnboundedReceiver, UnboundedSender, unbounded};
use futures_util::{SinkExt, StreamExt};
use jdesk_core::agent::{Agent, AgentCommand};
use jdesk_core::line::{LinePlace, RawLine};
use serde_json::{Map, Value, json};
use tokio::process::{ChildStderr, ChildStdin, ChildStdout};
use tokio::sync::{Notify, oneshot};
use tokio::time::{Instant, timeout, timeout_at};

use super::connection::ask;
use super::greeting::{AgentError, greet, refused, try_sign_in};
use super::process::{self, AgentProcess, ExitWatch, LineReader};
use crate::error::HelperError;
use crate::scope;
use crate::writer::Writer;

/// How long the agent may take to answer one request, or to start.
const ANSWER_LIMIT: Duration = Duration::from_secs(60);
/// How long it may take to close its session.
const CLOSE_LIMIT: Duration = Duration::from_secs(2);

/// What the agent's process is started with.
pub struct SideStart {
    pub agent: Arc<dyn Agent>,
    pub command: AgentCommand,
    pub environment: HashMap<String, String>,
    pub folder: PathBuf,
    pub scope: String,
    pub writer: Writer,
}

pub struct SideAgent {
    agent: Arc<dyn Agent>,
    process: AgentProcess,
    scope: String,
    heard: Arc<Heard>,
    client: ConnectionTo<AgentRole>,
    /// The agent's reply to `initialize`.
    pub initialized: Value,
    writer: Writer,
    /// The agent's input stays open until this is dropped.
    keep_open: oneshot::Sender<()>,
}

/// Says of a `session/update` message whether it is kept.
pub type Filter = Box<dyn Fn(&Value) -> bool + Send>;

/// The agent's `session/update` messages that nobody has taken yet, in order.
#[derive(Default)]
struct Heard {
    updates: Mutex<Vec<String>>,
    /// Which updates are kept. All of them when it is not set.
    filter: Mutex<Option<Filter>>,
    news: Notify,
}

impl SideAgent {
    /// Starts the agent and signs it in. When it fails, nothing of the agent is left.
    pub async fn start(start: SideStart) -> Result<SideAgent, AgentError> {
        let SideStart {
            agent,
            command,
            environment,
            folder,
            scope,
            writer,
        } = start;
        let mut child = process::start(&command, environment, &folder, &scope)?;
        let pipes = (child.stdin.take(), child.stdout.take(), child.stderr.take());
        let mut process = AgentProcess::hold(child);
        let (Some(input), Some(output), Some(errors)) = pipes else {
            return Err(AgentError::Closed);
        };

        let heard = Arc::new(Heard::default());
        let (to_client, from_agent) = unbounded();
        let (from_client, to_agent) = unbounded::<String>();
        let transport = Lines::new(from_client.sink_map_err(io::Error::other), from_agent);
        tokio::spawn(write_input(input, to_agent));
        tokio::spawn(read_output(
            output,
            to_client,
            process.exit(),
            Arc::clone(&heard),
            Arc::clone(&agent),
            writer.clone(),
        ));
        tokio::spawn(drop_errors(errors, process.exit()));
        let (tell_client, client) = oneshot::channel();
        let (keep_open, closed) = oneshot::channel();
        tokio::spawn(connect(transport, tell_client, closed));

        let greeted = timeout(ANSWER_LIMIT, async {
            let client = client.await.map_err(|_| AgentError::Closed)?;
            let initialized = greet(agent.as_ref(), &client, &writer).await?;
            try_sign_in(agent.as_ref(), &client).await?;
            Ok((client, initialized))
        });
        match greeted
            .await
            .unwrap_or(Err(AgentError::TooSlow(ANSWER_LIMIT)))
        {
            Ok((client, initialized)) => Ok(SideAgent {
                agent,
                process,
                scope,
                heard,
                client,
                initialized,
                writer,
                keep_open,
            }),
            Err(error) => {
                end(&mut process, &scope).await?;
                Err(error)
            }
        }
    }

    pub async fn note_opened(&self, opened: &Value) -> Result<(), HelperError> {
        self.writer
            .observe_offer(self.agent.as_ref(), &opened["configOptions"])
            .await
    }

    /// `what` completes "The agent refused ..." when it does.
    pub async fn ask(&self, method: &str, params: Value, what: &str) -> Result<Value, AgentError> {
        self.ask_raw(method, params)
            .await?
            .map_err(refused(self.agent.as_ref(), what))
    }

    /// The same for a request that may take longer than a usual one.
    pub async fn ask_within(
        &self,
        limit: Duration,
        method: &str,
        params: Value,
        what: &str,
    ) -> Result<Value, AgentError> {
        timeout(limit, ask(&self.client, method, params))
            .await
            .map_err(|_| AgentError::TooSlow(limit))?
            .map_err(refused(self.agent.as_ref(), what))
    }

    /// Gives an error of the agent as it came, for a caller that reads it.
    pub async fn ask_raw(
        &self,
        method: &str,
        params: Value,
    ) -> Result<Result<Value, Error>, AgentError> {
        timeout(ANSWER_LIMIT, ask(&self.client, method, params))
            .await
            .map_err(|_| AgentError::TooSlow(ANSWER_LIMIT))
    }

    /// Drops from now on every `session/update` that the filter does not keep, as soon as it comes.
    pub fn keep_only(&self, filter: Option<Filter>) {
        *self
            .heard
            .filter
            .lock()
            .unwrap_or_else(PoisonError::into_inner) = filter;
    }

    /// Takes every `session/update` that has come so far. Those that came before a reply are there once the reply is.
    pub fn take_updates(&self) -> Vec<String> {
        std::mem::take(&mut *self.heard.lock())
    }

    /// Waits for an update of this kind and gives its `update`. `None` when none comes in time.
    pub async fn wait_for_update(&self, kind: &str, limit: Duration) -> Option<Value> {
        let deadline = Instant::now() + limit;
        loop {
            // Made before the look, so that an update just after it is not missed.
            let news = self.heard.news.notified();
            for text in self.take_updates() {
                let mut message: Value = serde_json::from_str(&text).unwrap_or_default();
                let update = message["params"]["update"].take();
                if update["sessionUpdate"] == kind {
                    return Some(update);
                }
            }
            timeout_at(deadline, news).await.ok()?;
        }
    }

    /// Closes the session, if one is open, and ends the agent with everything it started.
    pub async fn end(mut self, session_id: Option<&str>) -> Result<(), HelperError> {
        if let Some(session_id) = session_id {
            let params = json!({ "sessionId": session_id });
            // One that does not answer in time loses nothing that was asked of it.
            let _ = timeout(CLOSE_LIMIT, ask(&self.client, "session/close", params)).await;
        }
        drop(self.keep_open);
        end(&mut self.process, &self.scope).await
    }
}

/// The process joins its scope before it becomes the agent, so a second try finds a scope that systemd made late.
async fn end(process: &mut AgentProcess, scope: &str) -> Result<(), HelperError> {
    let has_ended = matches!(scope::end(scope).await, Ok(true));
    process.end().await;
    if !has_ended {
        scope::end(scope).await?;
    }
    Ok(())
}

impl Heard {
    fn keeps(&self, message: &Value) -> bool {
        let filter = self.filter.lock().unwrap_or_else(PoisonError::into_inner);
        filter.as_ref().is_none_or(|filter| filter(message))
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, Vec<String>> {
        self.updates.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

async fn write_input(mut input: ChildStdin, mut to_agent: UnboundedReceiver<String>) {
    while let Some(line) = to_agent.next().await {
        if process::write_line(&mut input, &line).await.is_err() {
            return;
        }
    }
}

async fn read_output(
    output: ChildStdout,
    to_client: UnboundedSender<io::Result<String>>,
    exit: ExitWatch,
    heard: Arc<Heard>,
    agent: Arc<dyn Agent>,
    writer: Writer,
) {
    let mut reader = LineReader::new(output, exit);
    while let Some(text) = reader.next().await {
        // An agent may print something that is no message. The crate would answer it with an error.
        let Ok(message) = serde_json::from_str::<Map<String, Value>>(&text) else {
            continue;
        };
        let message = Value::Object(message);
        if message["method"] == "auth/status_update" {
            let place = LinePlace {
                segment_id: String::new(),
                number: 0,
            };
            if let Some(account) = agent.account(&RawLine { place, message }) {
                let _ = writer.save_account(agent.kind(), account);
            }
            continue;
        }
        if message["method"] == "session/update" {
            // The crate has no use for it.
            if heard.keeps(&message) {
                heard.lock().push(text);
                heard.news.notify_waiters();
            }
            continue;
        }
        // Fails once the input is closed, and then nobody waits for a reply.
        let _ = to_client.unbounded_send(Ok(text));
    }
}

/// An agent whose error output nobody reads would stand still. It can hold the text of a chat, so it is not logged.
async fn drop_errors(errors: ChildStderr, exit: ExitWatch) {
    let mut reader = LineReader::new(errors, exit);
    while reader.next().await.is_some() {}
}

/// Runs the crate's client until `closed`. Its handle goes out on `tell_client`.
async fn connect(
    transport: Lines<
        impl futures_util::Sink<String, Error = io::Error> + Send + 'static,
        UnboundedReceiver<io::Result<String>>,
    >,
    tell_client: oneshot::Sender<ConnectionTo<AgentRole>>,
    closed: oneshot::Receiver<()>,
) {
    let client = Client
        .v1()
        .name("jdesk")
        .on_receive_request(
            async |request: UntypedMessage, responder: Responder, _: ConnectionTo<AgentRole>| {
                // No turn runs, so there is nothing that the user could be asked.
                let error = Error::method_not_found().data(json!(request.method()));
                responder.respond_with_error(error)
            },
            on_receive_request!(),
        )
        .on_receive_notification(
            // The raw line is kept already.
            async |_: UntypedMessage, _: ConnectionTo<AgentRole>| Ok(()),
            on_receive_notification!(),
        );
    // The requests that wait fail when the connection does, so its own error says nothing new.
    let _ = client
        .connect_with(transport, async move |client: ConnectionTo<AgentRole>| {
            let _ = tell_client.send(client);
            let _ = closed.await;
            Ok(())
        })
        .await;
}
