//! A session that belongs to no chat, to ask an agent something about itself.

use std::sync::Arc;

use jdesk_core::agent::Agent;
use serde_json::{Value, json};

use super::Services;
use super::places::SidePlace;
use crate::acp::{AgentError, SideAgent};
use crate::error::HelperError;

pub struct SideSession {
    pub agent: SideAgent,
    pub id: String,
    /// The agent's reply to `session/new`.
    pub opened: Value,
}

impl SideSession {
    /// Opens it in an empty folder, so that nothing there can run. When it fails, nothing of the agent is left.
    pub async fn open(
        services: &Services,
        agent: Arc<dyn Agent>,
        place: &SidePlace,
    ) -> Result<SideSession, AgentError> {
        let folder = services
            .data
            .open_empty_folder(&place.name)
            .map_err(HelperError::Store)?;
        let is_safe = services.trust.allows(Arc::clone(&agent), &folder).await?;
        if !is_safe {
            return Err(AgentError::NotTrusted(folder));
        }
        let start = services.side_start(agent, &place.name, folder.clone());
        let agent = SideAgent::start(start).await?;
        let params = json!({ "cwd": folder, "mcpServers": [] });
        let opened = agent.ask("session/new", params, "to open a session").await;
        let id = opened
            .as_ref()
            .ok()
            .and_then(|opened| opened["sessionId"].as_str())
            .map(str::to_string);
        match (opened, id) {
            (Ok(opened), Some(id)) => Ok(SideSession { agent, id, opened }),
            (opened, _) => {
                agent.end(None).await?;
                let without_id = AgentError::Refused {
                    what: "to open a session".to_string(),
                    reason: "it gave no session ID".to_string(),
                };
                Err(opened.err().unwrap_or(without_id))
            }
        }
    }

    pub async fn end(self) -> Result<(), HelperError> {
        self.agent.end(Some(&self.id)).await
    }
}
