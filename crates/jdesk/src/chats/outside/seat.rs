//! The process that an agent is asked in about sessions from outside. It is apart from the chats' own, because an agent
//! refuses to read a session that is open on the same connection.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use agent_client_protocol::Error;
use jdesk_core::agent::Agent as AgentRules;
use jdesk_core::outside::can_read_sessions;
use jdesk_core::record::Agent;
use serde_json::Value;
use tokio::sync::{Mutex, OwnedMutexGuard};

use super::super::Services;
use super::super::error::ChatError;
use super::super::places::SidePlace;
use crate::acp::{AgentError, SideAgent};
use crate::error::HelperError;

/// How long the process stays with nothing to do. It is longer than the pause between two reads of a chat that is followed.
const IDLE_LIMIT: Duration = Duration::from_secs(5);

/// How long work in the background waits before it looks for a free place again.
const PLACE_PAUSE: Duration = Duration::from_secs(2);

/// Holds the agent's process while there is one. One question is asked at a time.
pub struct Seat {
    kind: Agent,
    /// Whether the agent said so when it last started.
    can_read: AtomicBool,
    seated: Arc<Mutex<Option<Seated>>>,
}

pub struct Seated {
    agent: SideAgent,
    place: SidePlace,
    used_at: Instant,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Urgency {
    /// Takes a place only when one is free.
    Background,
    /// An idle chat goes to sleep when there is no free place.
    UserWaits,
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
    pub fn new(kind: Agent) -> Seat {
        Seat {
            kind,
            can_read: AtomicBool::new(false),
            seated: Arc::default(),
        }
    }

    /// Starts the agent if it is not there. `None` when no place is free for work in the background.
    pub async fn take(
        &self,
        services: &Services,
        urgency: Urgency,
    ) -> Result<Option<Lease>, ChatError> {
        let agent = services.agent(self.kind)?;
        let mut seated = self.hold().await;
        if seated.is_none() {
            let name = format!("outside-{}", self.kind.name());
            let place = match urgency {
                Urgency::UserWaits => services.places.take_beside(&name).await?,
                Urgency::Background => match services.places.take_free(&name) {
                    Some(place) => place,
                    None => return Ok(None),
                },
            };
            let started = start(services, Arc::clone(&agent), place).await?;
            let can_read = can_read_sessions(&started.agent.initialized);
            self.can_read.store(can_read, Ordering::Relaxed);
            *seated = Some(started);
        }
        Ok(Some(Lease { agent, seated }))
    }

    /// Whether the agent gives a session's history without opening it. False until it has started once.
    pub fn can_read(&self) -> bool {
        self.can_read.load(Ordering::Relaxed)
    }

    /// Starts the agent if it is not there, once a place is free. `None` when the helper stops.
    pub async fn wait(&self, services: &Services) -> Result<Option<Lease>, ChatError> {
        while !services.places.is_closed() {
            if let Some(lease) = self.take(services, Urgency::Background).await? {
                return Ok(Some(lease));
            }
            tokio::time::sleep(PLACE_PAUSE).await;
        }
        Ok(None)
    }

    /// Keeps everybody else from asking the agent. It starts nothing.
    pub async fn hold(&self) -> OwnedMutexGuard<Option<Seated>> {
        Arc::clone(&self.seated).lock_owned().await
    }

    /// Ends the process when it has had nothing to do for a while, or when a chat waits for its place.
    pub fn leave_when_idle(&self, services: &Arc<Services>) {
        let Ok(mut seated) = Arc::clone(&self.seated).try_lock_owned() else {
            return;
        };
        let is_due = seated.as_ref().is_some_and(|seated| {
            seated.used_at.elapsed() >= IDLE_LIMIT || services.places.is_wanted()
        });
        if is_due {
            let services = Arc::clone(services);
            tokio::spawn(async move {
                if let Err(error) = leave(&mut seated).await {
                    let log = &services.log;
                    log.warn(&format!("could not end an agent: {error}"));
                }
            });
        }
    }
}

async fn start(
    services: &Services,
    agent: Arc<dyn AgentRules>,
    place: SidePlace,
) -> Result<Seated, ChatError> {
    let folder = services
        .data
        .open_empty_folder(&place.name)
        .map_err(HelperError::Store)?;
    let start = services.side_start(agent, &place.name, folder);
    Ok(Seated {
        agent: SideAgent::start(start).await?,
        place,
        used_at: Instant::now(),
    })
}

async fn leave(seated: &mut Option<Seated>) -> Result<(), HelperError> {
    let Some(Seated { agent, place, .. }) = seated.take() else {
        return Ok(());
    };
    let ended = agent.end(None).await;
    drop(place);
    ended
}

impl Lease {
    /// Fails when the agent gives no answer. Its process is ended then.
    pub async fn ask(&mut self, method: &str, params: Value) -> Result<Answered, ChatError> {
        let Some(seated) = self.seated.as_mut() else {
            return Err(AgentError::Closed.into());
        };
        // What came between two questions is about neither.
        seated.agent.take_updates();
        let reply = seated.agent.ask_raw(method, params).await;
        seated.used_at = Instant::now();
        let updates = seated.agent.take_updates();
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
