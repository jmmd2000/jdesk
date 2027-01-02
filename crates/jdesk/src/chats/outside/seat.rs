//! The process that an agent is asked in about sessions from outside. It is apart from the chats' own, because an agent
//! refuses to read a session that is open on the same connection.
//!
//! It takes none of the places of the chats, so a chat never waits for it. It starts only while there is memory for it.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use agent_client_protocol::Error;
use jdesk_core::agent::Agent as AgentRules;
use jdesk_core::outside::can_read_sessions;
use jdesk_core::record::Agent;
use serde_json::Value;
use tokio::sync::{Mutex, OwnedMutexGuard};

use super::super::error::ChatError;
use super::super::{Reason, Services};
use crate::acp::{AgentError, Filter, SideAgent};
use crate::error::HelperError;

/// How long the process stays with nothing to do. It is longer than the pause between two reads of a chat that is followed.
const IDLE_LIMIT: Duration = Duration::from_secs(5);
/// How long work in the background waits before it looks for free memory again.
const MEMORY_PAUSE: Duration = Duration::from_secs(2);

/// Holds the agent's process while there is one. One question is asked at a time.
pub struct Seat {
    kind: Agent,
    /// What it is for, which is a part of the name of its place.
    task: &'static str,
    /// Whether the agent said so when it last started.
    can_read: AtomicBool,
    seated: Arc<Mutex<Option<Seated>>>,
}

pub struct Seated {
    agent: SideAgent,
    used_at: Instant,
}

/// The agent, ready to be asked. Nobody else asks it until this is dropped.
pub struct Lease {
    pub agent: Arc<dyn AgentRules>,
    seated: OwnedMutexGuard<Option<Seated>>,
}

/// What came of a question. The updates are those that the agent sent before its reply.
pub struct Answered {
    pub reply: Result<Value, Error>,
    pub updates: Vec<String>,
}

impl Seat {
    pub fn new(kind: Agent, task: &'static str) -> Seat {
        Seat {
            kind,
            task,
            can_read: AtomicBool::new(false),
            seated: Arc::default(),
        }
    }

    /// Starts the agent if it is not there. Fails when too little memory is free, and when the helper stops.
    pub async fn take(
        &self,
        services: &Services,
        reason: Option<Reason>,
    ) -> Result<Lease, ChatError> {
        let agent = services.agent(self.kind).await?;
        let mut seated = self.hold().await;
        if seated.is_none() {
            if services.places.is_closed() {
                return Err(ChatError::Stopping);
            }
            if !services.places.has_memory() {
                return Err(ChatError::LowMemory);
            }
            let started = start(services, Arc::clone(&agent), self.task, reason).await?;
            let can_read = can_read_sessions(&started.agent.initialized);
            self.can_read.store(can_read, Ordering::Relaxed);
            *seated = Some(started);
        }
        Ok(Lease { agent, seated })
    }

    /// Does the same for work in the background, which waits until there is memory.
    pub async fn wait(&self, services: &Services) -> Result<Lease, ChatError> {
        loop {
            match self.take(services, Some(Reason::OutsideChats)).await {
                Err(ChatError::LowMemory) => tokio::time::sleep(MEMORY_PAUSE).await,
                taken => return taken,
            }
        }
    }

    /// Whether the agent gives a session's history without opening it. False until it has started once.
    pub fn can_read(&self) -> bool {
        self.can_read.load(Ordering::Relaxed)
    }

    /// Whether somebody asks the agent something now.
    pub fn is_busy(&self) -> bool {
        self.seated.try_lock().is_err()
    }

    /// Ends the process, if there is one.
    pub async fn clear(&self) -> Result<(), HelperError> {
        leave(&mut *self.hold().await).await
    }

    /// Keeps everybody else from asking the agent. It starts nothing.
    pub async fn hold(&self) -> OwnedMutexGuard<Option<Seated>> {
        Arc::clone(&self.seated).lock_owned().await
    }

    /// Ends the process when it has had nothing to do for a while.
    pub fn leave_when_idle(&self, services: &Arc<Services>) {
        let Ok(mut seated) = Arc::clone(&self.seated).try_lock_owned() else {
            return;
        };
        let is_due = seated
            .as_ref()
            .is_some_and(|seated| seated.used_at.elapsed() >= IDLE_LIMIT);
        if is_due {
            let services = Arc::clone(services);
            tokio::spawn(async move {
                if let Err(error) = leave(&mut seated).await {
                    let log = &services.log;
                    log.trouble("could not end an agent", &error);
                }
            });
        }
    }
}

async fn start(
    services: &Services,
    agent: Arc<dyn AgentRules>,
    task: &str,
    reason: Option<Reason>,
) -> Result<Seated, ChatError> {
    let name = format!("{task}-{}", agent.kind().name());
    let folder = services
        .data
        .open_empty_folder(&name)
        .map_err(HelperError::Store)?;
    let command = agent.command();
    let start = services.side_start(agent, command, &name, folder, reason)?;
    Ok(Seated {
        agent: SideAgent::start(start).await?,
        used_at: Instant::now(),
    })
}

async fn leave(seated: &mut Option<Seated>) -> Result<(), HelperError> {
    match seated.take() {
        Some(seated) => seated.agent.end(None).await,
        None => Ok(()),
    }
}

impl Lease {
    /// Fails when the agent gives no answer. Its process is ended then.
    pub async fn ask(&mut self, method: &str, params: Value) -> Result<Answered, ChatError> {
        self.ask_and_keep(method, params, None).await
    }

    /// Does the same, and keeps only some of the updates.
    pub async fn ask_and_keep(
        &mut self,
        method: &str,
        params: Value,
        filter: Option<Filter>,
    ) -> Result<Answered, ChatError> {
        let Some(seated) = self.seated.as_mut() else {
            return Err(AgentError::Closed.into());
        };
        // What came between two questions is about neither.
        seated.agent.take_updates();
        seated.agent.keep_only(filter);
        let reply = seated.agent.ask_raw(method, params).await;
        seated.used_at = Instant::now();
        let updates = seated.agent.take_updates();
        if matches!(method, "session/load" | "session/resume")
            && let Ok(Ok(opened)) = &reply
        {
            let _ = seated.agent.note_opened(opened).await;
        }
        let is_closed = matches!(&reply, Ok(Err(error))
            if agent_client_protocol::is_incoming_transport_closed(error));
        match reply {
            Ok(reply) if !is_closed => Ok(Answered { reply, updates }),
            Ok(_) => self.give_up(AgentError::Closed).await,
            Err(error) => self.give_up(error).await,
        }
    }

    /// Ends the process at once, for work that needs the agent no more.
    pub async fn leave(mut self) -> Result<(), HelperError> {
        leave(&mut self.seated).await
    }

    async fn give_up(&mut self, error: AgentError) -> Result<Answered, ChatError> {
        leave(&mut self.seated).await?;
        Err(error.into())
    }
}
