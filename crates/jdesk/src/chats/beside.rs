//! A session that belongs to no chat, to ask an agent something about itself.

use std::sync::Arc;

use jdesk_core::agent::Agent;
use serde_json::{Value, json};

use super::Services;
use super::places::SidePlace;
use crate::acp::{AgentError, SideAgent, shows_sign_in};
use crate::error::HelperError;

pub struct SideSession {
    pub agent: SideAgent,
    pub id: String,
    /// The agent's reply to `session/new`.
    pub opened: Value,
}

impl SideSession {
    /// Opens it in an empty folder, so that nothing there can run. When it fails, nothing of the agent is left.
    /// `earlier` is a session to go on with, if the agent still has it. `meta` goes with a new one.
    pub async fn open(
        services: &Services,
        agent: Arc<dyn Agent>,
        place: &SidePlace,
        earlier: Option<&str>,
        meta: Option<Value>,
    ) -> Result<SideSession, AgentError> {
        let kind = agent.kind();
        let opened = SideSession::try_open(services, agent, place, earlier, meta).await;
        if let Some(is_signed_in) = shows_sign_in(&opened) {
            services.writer.save_sign_in(kind, is_signed_in).await?;
        }
        opened
    }

    async fn try_open(
        services: &Services,
        agent: Arc<dyn Agent>,
        place: &SidePlace,
        earlier: Option<&str>,
        meta: Option<Value>,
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
        if let Some(id) = earlier {
            let params = json!({ "sessionId": id, "cwd": folder, "mcpServers": [] });
            match agent.ask_raw("session/resume", params).await {
                Ok(Ok(opened)) => {
                    let id = id.to_string();
                    return Ok(SideSession { agent, id, opened });
                }
                // The agent no longer has it.
                Ok(Err(_)) => {}
                Err(error) => {
                    agent.end(None).await?;
                    return Err(error);
                }
            }
        }
        let mut params = json!({ "cwd": folder, "mcpServers": [] });
        if let Some(meta) = meta {
            params["_meta"] = meta;
        }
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
