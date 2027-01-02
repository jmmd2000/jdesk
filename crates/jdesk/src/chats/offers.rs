//! Checks what each agent offers in a session with no chat.

use std::collections::HashMap;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use futures_util::future::join_all;
use jdesk_core::agent::Agent as AgentRules;
use jdesk_core::options::{Offer, chosen_options, session_options, slash_commands};
use jdesk_core::record::Agent;
use tokio::sync::Mutex as AsyncMutex;

use super::beside::{Opening, SideSession};
use super::error::ChatError;
use super::look_again;
use super::places::SidePlace;
use super::{Reason, Services};
use crate::acp::AgentError;
use crate::clock;

/// How long the slash commands may take after the session is open. An agent may have none.
const COMMANDS_LIMIT: Duration = Duration::from_secs(2);
const CHECK_INTERVAL: Duration = Duration::from_hours(6);
const CHECK_INTERVAL_MILLISECONDS: i64 = CHECK_INTERVAL.as_millis() as i64;

pub fn is_old(seen_at: Option<i64>) -> bool {
    let now = clock::now_milliseconds();
    seen_at.is_none_or(|seen| now.saturating_sub(seen) >= CHECK_INTERVAL_MILLISECONDS || seen > now)
}

/// What has been asked since the helper started.
#[derive(Default)]
pub struct Asked {
    /// Held while agents are asked, because they can take every place that is free.
    asking: AsyncMutex<()>,
    attempts: Mutex<HashMap<&'static str, Instant>>,
}

impl Asked {
    fn is_recent(&self, agent: Agent) -> bool {
        self.lock()
            .get(agent.name())
            .is_some_and(|at| at.elapsed() < CHECK_INTERVAL)
    }

    fn note_attempt(&self, agent: Agent) {
        self.lock().insert(agent.name(), Instant::now());
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, HashMap<&'static str, Instant>> {
        self.attempts.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// Asks these agents at the same time, on a task of its own. One that finds no free place is asked once the others are
/// done, and is left for the next call when there is still none.
pub fn ask_in_background(services: &Arc<Services>, agents: Vec<Agent>) {
    let asked = &services.asked;
    let agents: Vec<Agent> = agents
        .into_iter()
        .filter(|agent| !asked.is_recent(*agent))
        .collect();
    if agents.is_empty() {
        return;
    }
    let services = Arc::clone(services);
    tokio::spawn(async move {
        let Ok(_asking) = services.asked.asking.try_lock() else {
            return;
        };
        let asked = join_all(agents.iter().map(|kind| ask_one(&services, *kind))).await;
        for (kind, has_asked) in agents.into_iter().zip(asked) {
            if !has_asked {
                ask_one(&services, kind).await;
            }
        }
    });
}

/// Gives false when no place is free.
async fn ask_one(services: &Services, kind: Agent) -> bool {
    if services.asked.is_recent(kind) {
        return true;
    }
    let Ok(agent) = services.agent(kind).await else {
        return true;
    };
    let Some(place) = services.places.take_free(&format!("offer-{}", kind.name())) else {
        return false;
    };
    services.asked.note_attempt(kind);
    let answer = read_offer(services, agent, &place, Some(Reason::Offers)).await;
    drop(place);
    if services.places.is_closed() {
        return true;
    }
    let log = &services.log;
    let saved = match answer {
        Ok(offer) => services.writer.save_offer(kind, offer, true).await,
        Err(AgentError::AutomaticStartLimit) => return true,
        Err(error) => {
            log.trouble(
                &format!("{} did not tell what it offers", kind.title()),
                &error,
            );
            return true;
        }
    };
    match saved {
        Ok(()) => log.info(&format!("asked {} what it offers", kind.title())),
        Err(error) => log.failure("could not save what an agent offers", &error),
    }
    true
}

/// Asks one agent now, whatever came of the times before. Gives its models if the check found any.
pub async fn check(
    services: &Services,
    kind: Agent,
    reason: Option<Reason>,
) -> Result<Option<Offer>, ChatError> {
    if let Err(ChatError::AgentUnavailable(_, problem)) = services.agent(kind).await {
        look_again::now(services, &problem).await;
    }
    let agent = match services.agent(kind).await {
        Err(ChatError::AgentUnavailable(..)) => return Ok(None),
        agent => agent?,
    };
    let _asking = services.asked.asking.lock().await;
    let place = services.places.take_free(&format!("offer-{}", kind.name()));
    let place = place.ok_or_else(|| {
        ChatError::AgentFailed("Too many chats are awake. Try again when one sleeps".to_string())
    })?;
    services.asked.note_attempt(kind);
    match read_offer(services, agent, &place, reason).await {
        Ok(offer) => {
            services
                .writer
                .save_offer(kind, offer.clone(), true)
                .await?;
            Ok((!offer.options.models.is_empty()).then_some(offer))
        }
        Err(AgentError::NotSignedIn(_)) => Ok(None),
        Err(error) => Err(ChatError::AgentFailed(error.to_string())),
    }
}

/// Opens a session, sends no prompt and closes it again.
async fn read_offer(
    services: &Services,
    agent: Arc<dyn AgentRules>,
    place: &SidePlace,
    reason: Option<Reason>,
) -> Result<Offer, AgentError> {
    let opening = Opening {
        is_offer_check: true,
        reason,
        ..Opening::default()
    };
    let session = SideSession::open(services, Arc::clone(&agent), place, opening).await?;
    let commands = session
        .agent
        .wait_for_update("available_commands_update", COMMANDS_LIMIT)
        .await;
    let config = session.opened["configOptions"].clone();
    session.end().await?;

    let mut options = session_options(&config);
    agent.complete_modes(&mut options.modes);
    Ok(Offer {
        options,
        commands: commands
            .map(|update| slash_commands(&update["availableCommands"]))
            .unwrap_or_default(),
        chosen: chosen_options(&config),
    })
}
