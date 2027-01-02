//! The subagents that a chat starts in other agents. Each is a chat of its own, in the same folder.

use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

use jdesk_core::agent::Agent as AgentRules;
use jdesk_core::child_mode::child_mode;
use jdesk_core::options::Offer;
use jdesk_core::record::{Agent, ChatStatus, HoldReason, Table};
use jdesk_core::subagent_tools::{
    ChildNews, MOST_IN_A_TURN, OfferedAgent, START_TOOL, StartArguments,
};
use jdesk_store::ResumePoint;
use serde_json::json;
use tokio::time::timeout;

use super::error::ChatError;
use super::task::Request;
use super::{Chats, LONGEST_TITLE, patch};
use crate::clock;
use crate::error::HelperError;
use crate::random;

/// How long one wait for subagents lasts. Of the three agents, Antigravity ends a call the soonest, after 180 seconds.
pub const WAIT_LIMIT: Duration = Duration::from_secs(150);

/// Why no subagent was started, or why there is nothing to wait for. The agent reads the text.
#[derive(Debug, thiserror::Error)]
pub enum ChildError {
    #[error("The user has turned off subagents in other agents, in the settings of jdesk.")]
    TurnedOff,
    #[error("A subagent can't start another one in another agent.")]
    IsChild,
    #[error("A subagent can be started only while a turn of this chat runs.")]
    NoTurn,
    #[error(
        "This turn has started {MOST_IN_A_TURN} subagents in other agents, and it can't start more."
    )]
    TooMany,
    #[error("{} is the agent of this chat. Use your own tools for a subagent of your own kind.", .0.title())]
    SameAgent(Agent),
    #[error("{} is not available on this PC.", .0.title())]
    Unavailable(Agent),
    #[error("{} has no model {model:?}. It has: {offered}.", .agent.title())]
    UnknownModel {
        agent: Agent,
        model: String,
        offered: String,
    },
    #[error(
        "This folder would make {} run a hook or an MCP server that the user has not allowed. Ask the user to start a \
         chat with {} in this folder, which asks about it, and then call {START_TOOL} again.",
        .0.title(), .0.title()
    )]
    NotTrusted(Agent),
    #[error("{} has no effort level {effort:?} for this model. Available levels: {offered}.", .agent.title())]
    UnknownEffort {
        agent: Agent,
        effort: String,
        offered: String,
    },
    #[error("The subagent has no title or no prompt.")]
    Empty,
    #[error("The call names no subagent.")]
    NoID,
    #[error("This chat has started no subagent with the ID {0:?}.")]
    UnknownChild(String),
    #[error("jdesk could not do it: {0}.")]
    Chat(#[from] ChatError),
}

impl From<HelperError> for ChildError {
    fn from(error: HelperError) -> ChildError {
        ChildError::Chat(error.into())
    }
}

/// A chat that may start a subagent now.
struct Parent {
    resume: ResumePoint,
    turn_id: String,
    agent: Arc<dyn AgentRules>,
}

impl Chats {
    /// The chat whose agent has this token for jdesk's own MCP server.
    pub fn caller(&self, token: &str) -> Option<String> {
        self.services.callers.chat_of(token)
    }

    /// The other agents that are on this PC, with their models.
    pub async fn agents_for_children(
        &self,
        parent_id: &str,
    ) -> Result<Vec<OfferedAgent>, ChildError> {
        let own = self.stored(parent_id).await?.segment.agent;
        let mut offered = Vec::new();
        for agent in Agent::ALL {
            if agent == own || self.services.agent(agent).await.is_err() {
                continue;
            }
            let saved = self
                .services
                .readers
                .read(move |reader| reader.offer(agent))
                .await?;
            let offer = match saved {
                Some(offer) if !offer.options.models.is_empty() => offer,
                _ => self.services.offer(agent).await?.unwrap_or_default(),
            };
            offered.push(OfferedAgent {
                agent,
                models: offer.options.models,
                efforts: offer
                    .options
                    .efforts
                    .into_iter()
                    .map(|choice| choice.value)
                    .collect(),
                current_model: offer.chosen.model,
                model_efforts: offer.options.model_efforts.unwrap_or_default(),
            });
        }
        Ok(offered)
    }

    /// Starts a subagent in the open turn of a chat and gives its ID. It may have to wait for a place.
    pub async fn start_child(
        self: &Arc<Self>,
        parent_id: &str,
        wanted: StartArguments,
    ) -> Result<String, ChildError> {
        let title: String = wanted.title.trim().chars().take(LONGEST_TITLE).collect();
        if title.is_empty() || wanted.prompt.trim().is_empty() {
            return Err(ChildError::Empty);
        }
        // Held until the rows are there, so that the count is right and a cancel finds every subagent.
        let _starting = self.starting_children.lock().await;
        let parent = self.check_parent(parent_id).await?;
        let agent = self.check_child(&parent, &wanted).await?;

        let child_id = random::uuid()?;
        let now = clock::now_milliseconds();
        let ResumePoint { chat, .. } = &parent.resume;
        let mode = child_mode(parent.agent.as_ref(), chat.mode.as_deref(), agent.as_ref());
        let row = json!({
            "project_id": chat.project_id,
            "folder": chat.folder,
            "title_by_user": title,
            "origin": "jdesk",
            "parent_chat_id": chat.id,
            "parent_turn_id": parent.turn_id,
            "mode": mode,
            "model": wanted.model,
            "effort": wanted.effort,
            "queue_held": true,
            "queue_held_reason": HoldReason::NoPlace,
            "created_at": now,
            "last_activity_at": now,
        });
        let segment = json!({
            "chat_id": child_id,
            "position": 1,
            "agent": wanted.agent,
            "source": "live",
            "started_at": now,
        });
        let prompt = json!({
            "chat_id": child_id,
            "position": 1,
            "text": wanted.prompt,
            "created_at": now,
        });
        let rows = vec![
            patch(Table::Chat, &child_id, row),
            patch(Table::Segment, &random::uuid()?, segment),
            patch(Table::QueuedPrompt, &random::uuid()?, prompt),
        ];
        self.services.writer.write(rows).await?;
        tokio::spawn(Arc::clone(self).run_child(parent_id.to_string(), child_id.clone()));
        Ok(child_id)
    }

    async fn check_parent(&self, parent_id: &str) -> Result<Parent, ChildError> {
        let id = parent_id.to_string();
        let read = self.services.readers.read(move |reader| {
            let turn_id = reader.open_turn(&id)?;
            let siblings = match &turn_id {
                Some(turn_id) => reader.children_of_turn(turn_id)?.len(),
                None => 0,
            };
            Ok((reader.settings()?, turn_id, siblings))
        });
        let (settings, turn_id, siblings) = read.await?;
        if !settings.allows_subagents_in_other_agents() {
            return Err(ChildError::TurnedOff);
        }
        let resume = self.stored(parent_id).await?;
        if resume.chat.parent_chat_id.is_some() {
            return Err(ChildError::IsChild);
        }
        let turn_id = turn_id
            .filter(|_| resume.chat.state != ChatStatus::Stopping)
            .ok_or(ChildError::NoTurn)?;
        if siblings >= MOST_IN_A_TURN {
            return Err(ChildError::TooMany);
        }
        Ok(Parent {
            agent: self.services.agent(resume.segment.agent).await?,
            resume,
            turn_id,
        })
    }

    /// Gives the rules of the agent that is wanted, if it can start with that model in the parent's folder.
    async fn check_child(
        &self,
        parent: &Parent,
        wanted: &StartArguments,
    ) -> Result<Arc<dyn AgentRules>, ChildError> {
        let kind = wanted.agent;
        if kind == parent.agent.kind() {
            return Err(ChildError::SameAgent(kind));
        }
        let agent = self
            .services
            .agent(kind)
            .await
            .map_err(|_| ChildError::Unavailable(kind))?;
        let offer = match &wanted.model {
            Some(model) => self.services.offer_for_model(kind, model).await?,
            None => None,
        };
        if let Some(offer) = offer {
            check_options(kind, wanted, &offer)?;
        }
        let folder = Path::new(&parent.resume.chat.folder);
        let trust = &self.services.trust;
        if !trust.allows(Arc::clone(&agent), folder).await? {
            return Err(ChildError::NotTrusted(kind));
        }
        Ok(agent)
    }

    /// Sends the prompt of a subagent once it has a place, and puts it to sleep when it is done.
    async fn run_child(self: Arc<Self>, parent_id: String, child_id: String) {
        let places = &self.services.places;
        let child = std::slice::from_ref(&child_id);
        let taken = tokio::select! {
            taken = places.take_for_child(&child_id, &parent_id) => taken,
            // It was cancelled or deleted before there was a place.
            _ = self.wait_for_children(&parent_id, child) => return,
        };
        let started = match taken {
            Ok(()) => {
                self.ask(&child_id, |reply| Request::StartAsChild { reply })
                    .await
            }
            Err(error) => Err(error),
        };
        match started {
            Ok(()) => {}
            // The next run of the helper marks it as cut short.
            Err(ChatError::Stopping) => return,
            Err(error) => {
                places.give_back(&child_id);
                self.note_not_started(&child_id, &error).await;
                return;
            }
        }
        match self.wait_for_children(&parent_id, child).await {
            Ok(_) => places.sleep_once_idle(&child_id),
            // It sleeps later, as any other chat does.
            Err(error) => {
                let log = &self.services.log;
                log.trouble(&format!("could not follow chat {child_id}"), &error);
            }
        }
    }

    async fn note_not_started(&self, child_id: &str, error: &ChatError) {
        let reason = error.to_string();
        let told = self
            .ask(child_id, |reply| Request::ChildNotStarted { reason, reply })
            .await;
        match told {
            // It was deleted while it waited.
            Ok(()) | Err(ChatError::UnknownChat) => {}
            Err(error) => {
                let log = &self.services.log;
                log.failure(
                    &format!("could not say why chat {child_id} did not start"),
                    &error,
                );
            }
        }
    }

    /// Waits until all of these subagents are done, or until `WAIT_LIMIT` has passed. Gives how each is getting on.
    pub async fn wait_a_while_for_children(
        &self,
        parent_id: &str,
        ids: &[String],
    ) -> Result<Vec<ChildNews>, ChildError> {
        if ids.is_empty() {
            return Err(ChildError::NoID);
        }
        match timeout(WAIT_LIMIT, self.wait_for_children(parent_id, ids)).await {
            Ok(done) => done,
            Err(_) => self.children(parent_id, ids).await,
        }
    }

    async fn wait_for_children(
        &self,
        parent_id: &str,
        ids: &[String],
    ) -> Result<Vec<ChildNews>, ChildError> {
        loop {
            // Made before the look, so that an end just after it is not missed.
            let changed = self.services.chat_moved.notified();
            let children = self.children(parent_id, ids).await?;
            if children.iter().all(ChildNews::is_over) {
                return Ok(children);
            }
            changed.await;
        }
    }

    async fn children(
        &self,
        parent_id: &str,
        ids: &[String],
    ) -> Result<Vec<ChildNews>, ChildError> {
        let mut children = Vec::new();
        for id in ids {
            let (parent, child) = (parent_id.to_string(), id.clone());
            let readers = &self.services.readers;
            let news = readers.read(move |reader| reader.child_news(&parent, &child));
            let news = news.await?;
            children.push(news.ok_or_else(|| ChildError::UnknownChild(id.clone()))?);
        }
        Ok(children)
    }

    /// Ends the subagents of a turn that are not done. Call it once the turn is on its way to its end, so that it can start
    /// no more of them.
    pub(super) async fn cancel_children(
        &self,
        parent_id: &str,
        turn_id: String,
    ) -> Result<(), ChildError> {
        let _starting = self.starting_children.lock().await;
        let readers = &self.services.readers;
        let ids = readers.read(move |reader| reader.children_of_turn(&turn_id));
        let children = self.children(parent_id, &ids.await?).await?;
        for child in children.iter().filter(|child| !child.is_over()) {
            self.ask(&child.id, |reply| Request::CancelAsChild { reply })
                .await?;
        }
        Ok(())
    }

    async fn stored(&self, chat_id: &str) -> Result<ResumePoint, ChatError> {
        let id = chat_id.to_string();
        let readers = &self.services.readers;
        let resume = readers.read(move |reader| reader.resume_point(&id)).await?;
        resume.ok_or(ChatError::UnknownChat)
    }
}

fn check_options(kind: Agent, wanted: &StartArguments, offer: &Offer) -> Result<(), ChildError> {
    let models = &offer.options.models;
    if let Some(model) = &wanted.model
        && !models.iter().any(|choice| choice.value == *model)
    {
        let names: Vec<&str> = models.iter().map(|choice| choice.value.as_str()).collect();
        return Err(ChildError::UnknownModel {
            agent: kind,
            model: model.clone(),
            offered: names.join(", "),
        });
    }
    let Some(effort) = &wanted.effort else {
        return Ok(());
    };
    let levels = wanted
        .model
        .as_ref()
        .and_then(|model| offer.options.model_efforts.as_ref()?.get(model));
    if let Some(levels) = levels
        && !levels.contains(effort)
    {
        let offered = if levels.is_empty() {
            "none".to_string()
        } else {
            levels.join(", ")
        };
        return Err(ChildError::UnknownEffort {
            agent: kind,
            effort: effort.clone(),
            offered,
        });
    }
    Ok(())
}
