//! A new chat whose agent starts while the user types the first prompt.

use std::path::PathBuf;
use std::sync::Arc;

use jdesk_core::api::ChatPrepareParams;
use jdesk_core::record::{Agent, Origin};
use tokio::sync::Mutex;

use super::prompt::Prompt;
use super::task::Request;
use super::{ChatError, Chats};
use crate::error::HelperError;
use crate::random;

/// What the agent of a new chat is started with. A chat with another set-up can't use it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SetUp {
    pub folder: PathBuf,
    pub agent: Agent,
    pub model: Option<String>,
    pub effort: Option<String>,
    pub mode: Option<String>,
}

struct PreparedChat {
    id: String,
    set_up: SetUp,
}

/// There is one at most. The lock is held while one is made.
#[derive(Default)]
pub struct Prepared(Mutex<Option<PreparedChat>>);

impl Chats {
    /// Starts the agent of a new chat with no prompt. The one that was prepared before goes, if it has another set-up.
    pub async fn prepare(self: &Arc<Self>, params: ChatPrepareParams) -> Result<(), ChatError> {
        let set_up = SetUp {
            folder: self.folder(&params.folder)?,
            agent: params.agent,
            model: params.model,
            effort: params.effort,
            mode: params.mode,
        };
        let agent = self.services.agent(set_up.agent).await?;
        if agent.keeps_unused_sessions() {
            return Ok(());
        }
        if !self.services.trust.allows(agent, &set_up.folder).await? {
            return Err(ChatError::FolderNotTrusted);
        }

        let mut prepared = self.prepared.0.lock().await;
        if let Some(chat) = prepared.take_if(|chat| chat.set_up != set_up) {
            self.drop_prepared(chat.id);
        }
        if let Some(chat) = prepared.as_ref() {
            return self.wake_ahead(&chat.id).await;
        }
        let id = random::uuid()?;
        self.services.places.take(&id).await?;
        let saved = self.save_new_chat(&id, &set_up, Origin::Prepared, None, None);
        if let Err(error) = saved.await {
            self.services.places.give_back(&id);
            return Err(error);
        }
        let chat = prepared.insert(PreparedChat { id, set_up });
        self.wake_ahead(&chat.id).await
    }

    /// Sends the first prompt to the agent that was prepared, and gives the ID of its chat. `None` when there is none with this
    /// set-up, or when it can't take the prompt.
    pub(super) async fn start_prepared(
        &self,
        set_up: &SetUp,
        project_id: &Option<String>,
        handover: &Option<String>,
        prompt: &Prompt,
    ) -> Option<String> {
        let mut prepared = self.prepared.0.lock().await;
        let chat_id = prepared.as_ref().filter(|chat| chat.set_up == *set_up)?;
        let chat_id = chat_id.id.clone();
        let started = self.ask(&chat_id, |reply| Request::StartPrepared {
            project_id: project_id.clone(),
            handover: handover.clone(),
            prompt: prompt.clone(),
            reply,
        });
        // A chat that didn't take it stays here until it sleeps, and is deleted then.
        started.await.ok()?;
        *prepared = None;
        Some(chat_id)
    }

    /// Deletes the prepared chat once its agent has ended, because no prompt came.
    pub(super) fn drop_prepared_that_sleeps(self: &Arc<Self>) {
        // It is being made or used now.
        let Ok(mut prepared) = self.prepared.0.try_lock() else {
            return;
        };
        let places = &self.services.places;
        if let Some(chat) = prepared.take_if(|chat| !places.is_awake(&chat.id)) {
            self.drop_prepared(chat.id);
        }
    }

    /// Nobody waits for it, because the agent takes a moment to end.
    fn drop_prepared(self: &Arc<Self>, chat_id: String) {
        let chats = Arc::clone(self);
        tokio::spawn(async move {
            if let Err(error) = chats.delete(&chat_id).await {
                let log = &chats.services.log;
                log.trouble("could not delete a prepared chat", &error);
            }
        });
    }

    /// Deletes the prepared chats that a stop of the helper left.
    pub async fn delete_prepared_left(&self) -> Result<(), HelperError> {
        let read = self.services.readers.read(|reader| reader.prepared_chats());
        for chat_id in read.await? {
            self.services.writer.delete_chat(chat_id.clone()).await?;
            self.services.data.delete_chat_files(&chat_id)?;
        }
        Ok(())
    }
}
