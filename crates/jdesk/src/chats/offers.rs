//! Asks each agent what it offers before its first chat, so that a new chat has models to pick from.

use std::collections::BTreeSet;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use jdesk_core::agent::Agent as AgentRules;
use jdesk_core::options::{Offer, chosen_options, session_options, slash_commands};
use jdesk_core::record::Agent;
use serde_json::{Value, json};

use super::Services;
use crate::acp::{AgentError, SideAgent};
use crate::error::HelperError;

/// How long the slash commands may take after the session is open. An agent may have none.
const COMMANDS_LIMIT: Duration = Duration::from_secs(2);

/// What has been asked since the helper started.
#[derive(Default)]
pub struct Asked {
    is_asking: AtomicBool,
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

/// Asks these agents one after the other, on a task of its own. An agent that finds no free place is left for the next
/// call.
pub fn ask_in_background(services: &Arc<Services>, agents: Vec<Agent>) {
    let asked = &services.asked;
    let agents: Vec<Agent> = agents
        .into_iter()
        .filter(|agent| !asked.has_failed(*agent))
        .collect();
    if agents.is_empty() || asked.is_asking.swap(true, Ordering::Relaxed) {
        return;
    }
    let services = Arc::clone(services);
    tokio::spawn(async move {
        for kind in agents {
            ask_one(&services, kind).await;
        }
        services.asked.is_asking.store(false, Ordering::Relaxed);
    });
}

async fn ask_one(services: &Services, kind: Agent) {
    let Ok(agent) = services.agent(kind) else {
        return;
    };
    let Some(place) = services.places.take_free(&format!("offer-{}", kind.name())) else {
        return;
    };
    let answer = read_offer(services, agent, &place.name).await;
    drop(place);
    if services.places.is_closed() {
        return;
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
            return;
        }
    };
    match saved {
        Ok(()) => log.info(&format!("asked {} what it offers", kind.title())),
        Err(error) => log.error(&format!("could not save what an agent offers: {error}")),
    }
}

/// Opens a session in an empty folder, sends no prompt and closes it again.
async fn read_offer(
    services: &Services,
    agent: Arc<dyn AgentRules>,
    name: &str,
) -> Result<Offer, AgentError> {
    let folder = services
        .data
        .open_empty_folder()
        .map_err(HelperError::Store)?;
    let is_safe = services.trust.allows(Arc::clone(&agent), &folder).await?;
    if !is_safe {
        return Err(AgentError::NotTrusted(folder));
    }
    let start = services.side_start(Arc::clone(&agent), name, folder.clone());
    let side = SideAgent::start(start).await?;
    let params = json!({ "cwd": folder, "mcpServers": [] });
    let opened = side.ask("session/new", params, "to open a session").await;
    let commands = match &opened {
        Ok(_) => {
            side.wait_for_update("available_commands_update", COMMANDS_LIMIT)
                .await
        }
        Err(_) => None,
    };
    let session_id = opened
        .as_ref()
        .ok()
        .and_then(|session| session["sessionId"].as_str());
    let ended = side.end(session_id).await;
    let session: Value = opened?;
    ended?;

    let config = &session["configOptions"];
    let mut options = session_options(config);
    options.modes.retain(|mode| agent.offers_mode(&mode.value));
    Ok(Offer {
        options,
        commands: commands
            .map(|update| slash_commands(&update["availableCommands"]))
            .unwrap_or_default(),
        chosen: chosen_options(config),
    })
}
