//! Asks each agent what it offers before its first chat, so that a new chat has models to pick from.

use std::collections::BTreeSet;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use futures_util::future::join_all;
use jdesk_core::agent::Agent as AgentRules;
use jdesk_core::options::{Offer, chosen_options, session_options, slash_commands};
use jdesk_core::record::Agent;
use tokio::sync::Mutex as AsyncMutex;

use super::Services;
use super::beside::{Opening, SideSession};
use super::error::ChatError;
use super::look_again;
use super::places::SidePlace;
use crate::acp::AgentError;

/// How long the slash commands may take after the session is open. An agent may have none.
const COMMANDS_LIMIT: Duration = Duration::from_secs(2);

/// What has been asked since the helper started.
#[derive(Default)]
pub struct Asked {
    /// Held while agents are asked, because they can take every place that is free.
    asking: AsyncMutex<()>,
    /// The agents that did not tell. They are asked again only after the helper's next start.
    failed: Mutex<BTreeSet<&'static str>>,
}

impl Asked {
    fn has_failed(&self, agent: Agent) -> bool {
        self.lock().contains(agent.name())
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, BTreeSet<&'static str>> {
        self.failed.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// Asks these agents at the same time, on a task of its own. One that finds no free place is asked once the others are
/// done, and is left for the next call when there is still none.
pub fn ask_in_background(services: &Arc<Services>, agents: Vec<Agent>) {
    let asked = &services.asked;
    let agents: Vec<Agent> = agents
        .into_iter()
        .filter(|agent| !asked.has_failed(*agent))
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
    let Ok(agent) = services.agent(kind).await else {
        return true;
    };
    let Some(place) = services.places.take_free(&format!("offer-{}", kind.name())) else {
        return false;
    };
    let answer = read_offer(services, agent, &place).await;
    drop(place);
    if services.places.is_closed() {
        return true;
    }
    let log = &services.log;
    let saved = match answer {
        Ok(offer) => services.writer.save_offer(kind, offer).await,
        Err(error) => {
            services.asked.lock().insert(kind.name());
            log.warn(&format!(
                "{} did not tell what it offers: {error}",
                kind.title()
            ));
            return true;
        }
    };
    match saved {
        Ok(()) => log.info(&format!("asked {} what it offers", kind.title())),
        Err(error) => log.error(&format!("could not save what an agent offers: {error}")),
    }
    true
}

/// Asks one agent now, whatever came of the times before. An agent that is not signed in, or that can't start, has told
/// what was asked.
pub async fn check(services: &Services, kind: Agent) -> Result<(), ChatError> {
    if let Err(ChatError::AgentUnavailable(_, problem)) = services.agent(kind).await {
        look_again::now(services, &problem).await;
    }
    let agent = match services.agent(kind).await {
        Err(ChatError::AgentUnavailable(..)) => return Ok(()),
        agent => agent?,
    };
    let _asking = services.asked.asking.lock().await;
    let place = services.places.take_free(&format!("offer-{}", kind.name()));
    let place = place.ok_or_else(|| {
        ChatError::AgentFailed("Too many chats are awake. Try again when one sleeps".to_string())
    })?;
    match read_offer(services, agent, &place).await {
        Ok(offer) => {
            services.asked.lock().remove(kind.name());
            Ok(services.writer.save_offer(kind, offer).await?)
        }
        Err(AgentError::NotSignedIn(_)) => Ok(()),
        Err(error) => Err(ChatError::AgentFailed(error.to_string())),
    }
}

/// Opens a session, sends no prompt and closes it again.
async fn read_offer(
    services: &Services,
    agent: Arc<dyn AgentRules>,
    place: &SidePlace,
) -> Result<Offer, AgentError> {
    let session =
        SideSession::open(services, Arc::clone(&agent), place, Opening::default()).await?;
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
