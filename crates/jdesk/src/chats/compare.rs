//! Sends one prompt to several agents or models at once, each in a chat of its own.

use jdesk_core::api::{ChatCompareParams, ChatCompareReply};

use super::prompt::{Prompt, is_uuid};
use super::task::Request;
use super::{ChatError, Chats, NewChat, NewPrompt};
use crate::random;

/// Two at least, because one has nothing to be compared with. More than three are hard to read side by side.
const FEWEST: usize = 2;
const MOST: usize = 3;

impl Chats {
    /// Makes a chat for each choice and sends the prompt to all of them. Everything is checked first, and the chats are saved
    /// in one write, so there is either every one or none.
    pub async fn compare(&self, params: ChatCompareParams) -> Result<ChatCompareReply, ChatError> {
        let group_id = match params.group_id {
            Some(id) if is_uuid(&id) => id,
            Some(_) => return Err(ChatError::BadGroupID),
            None => random::uuid()?,
        };
        let count = params.choices.len();
        if !(FEWEST..=MOST).contains(&count) {
            return Err(ChatError::GroupSize(count));
        }
        let prompt = NewPrompt {
            id: None,
            text: params.text,
            attachments: params.attachments.unwrap_or_default(),
        };
        let prompt = prompt.check(&self.services.contents).await?;

        let _starting = self.starting.lock().await;
        let known = group_id.clone();
        let readers = &self.services.readers;
        let chat_ids = readers
            .read(move |reader| reader.chats_of_group(&known))
            .await?;
        if !chat_ids.is_empty() {
            return Ok(ChatCompareReply { group_id, chat_ids });
        }

        let folder = self.folder(&params.folder)?;
        for choice in &params.choices {
            let agent = self.services.agent(choice.agent)?;
            let model = choice.model.as_deref();
            self.services.check_model(choice.agent, model).await?;
            if !self.services.trust.allows(agent, &folder).await? {
                return Err(ChatError::FolderNotTrusted);
            }
        }

        let mut chats = Vec::new();
        for choice in params.choices {
            chats.push(NewChat {
                id: random::uuid()?,
                agent: choice.agent,
                model: choice.model,
                effort: choice.effort,
                mode: choice.mode,
                handover: None,
                group_id: Some(group_id.clone()),
            });
        }
        let chat_ids: Vec<String> = chats.iter().map(|chat| chat.id.clone()).collect();
        self.services.places.take_all(&chat_ids).await?;
        if let Err(error) = self.save_new_chats(&folder, &chats).await {
            for id in &chat_ids {
                self.services.places.give_back(id);
            }
            return Err(error);
        }
        self.send_to_all(&chat_ids, &prompt).await?;
        Ok(ChatCompareReply { group_id, chat_ids })
    }

    /// Every chat gets the prompt, also after one that failed. Gives the first failure.
    async fn send_to_all(&self, chat_ids: &[String], prompt: &Prompt) -> Result<(), ChatError> {
        let mut sent = Ok(());
        for chat_id in chat_ids {
            let prompt = Prompt {
                id: random::uuid()?,
                text: prompt.text.clone(),
                attachments: prompt.attachments.clone(),
            };
            let done = self.ask(chat_id, |reply| Request::Prompt { prompt, reply });
            sent = sent.and(done.await);
        }
        sent
    }
}
