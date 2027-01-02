//! A session that belongs to no chat, to ask an agent something about itself.

use std::sync::Arc;

use jdesk_core::agent::{Agent, AgentCommand, Translated};
use jdesk_core::line::{LinePlace, RawLine, SentRequests};
use serde_json::{Value, json};

use super::places::SidePlace;
use super::quota_reply::said_by_agent;
use super::{Reason, Services};
use crate::acp::{AgentError, SideAgent, shows_sign_in};
use crate::error::HelperError;

/// How a session differs from an ordinary one of its agent.
#[derive(Default)]
pub struct Opening<'a> {
    /// A session to go on with, if the agent still has it.
    pub earlier: Option<&'a str>,
    pub reason: Option<Reason>,
    pub is_offer_check: bool,
    /// The `_meta` of a new one.
    pub meta: Option<Value>,
    /// Starts the agent in place of its own command.
    pub command: Option<AgentCommand>,
}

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
        opening: Opening<'_>,
    ) -> Result<SideSession, AgentError> {
        let kind = agent.kind();
        let is_offer_check = opening.is_offer_check;
        let opened = SideSession::try_open(services, agent, place, opening).await;
        if let Some(is_signed_in) = shows_sign_in(&opened) {
            services.writer.save_sign_in(kind, is_signed_in).await?;
        }
        if let Ok(session) = &opened
            && !is_offer_check
            && let Err(error) = session.agent.note_opened(&session.opened).await
        {
            services
                .log
                .failure("could not save what an agent offers", &error);
        }
        opened
    }

    async fn try_open(
        services: &Services,
        agent: Arc<dyn Agent>,
        place: &SidePlace,
        opening: Opening<'_>,
    ) -> Result<SideSession, AgentError> {
        let Opening {
            earlier,
            meta,
            command,
            reason,
            ..
        } = opening;
        let folder = services
            .data
            .open_empty_folder(&place.name)
            .map_err(HelperError::Store)?;
        let is_safe = services.trust.allows(Arc::clone(&agent), &folder).await?;
        if !is_safe {
            return Err(AgentError::NotTrusted(folder));
        }
        let command = command.unwrap_or_else(|| agent.command());
        let start = services.side_start(agent, command, &place.name, folder.clone(), reason)?;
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

    /// Takes the agent's words that nobody has taken yet.
    pub fn take_words(&self, agent: &dyn Agent) -> String {
        let mut words = String::new();
        for (number, line) in (0..).zip(&self.agent.take_updates()) {
            let place = LinePlace {
                segment_id: String::new(),
                number,
            };
            let line = RawLine::new(place, line);
            if let Translated::Update(changes) = agent.translate(&line, &SentRequests::default()) {
                words.push_str(&said_by_agent(&changes));
            }
        }
        words
    }

    pub async fn end(self) -> Result<(), HelperError> {
        self.agent.end(Some(&self.id)).await
    }
}
