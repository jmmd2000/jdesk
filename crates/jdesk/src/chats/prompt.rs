//! A prompt with its attachments: the check when it comes in, and the content that goes to the agent.

use std::sync::Arc;

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use jdesk_core::attachment::{
    Attachment, as_text, check_file, image_block, image_type, text_block,
};
use jdesk_store::{ContentStore, StoreError};
use serde_json::{Value, json};

use super::error::ChatError;
use crate::error::HelperError;

/// How many files may go with one prompt. An agent gets them all in one message.
const MOST_ATTACHMENTS: usize = 20;
/// The longest name of a file, in characters. No file on a disk has a longer one.
const LONGEST_NAME: usize = 255;

/// A prompt as a client sent it.
pub struct NewPrompt {
    pub text: String,
    pub attachments: Vec<Attachment>,
}

/// A prompt whose attachments are in the store and of a kind that an agent takes.
pub struct Prompt {
    pub text: String,
    pub attachments: Vec<Attachment>,
}

impl NewPrompt {
    /// The type and the size of each attachment are read from its bytes, whatever the client said.
    pub async fn check(self, contents: &Arc<ContentStore>) -> Result<Prompt, ChatError> {
        if self.text.trim().is_empty() && self.attachments.is_empty() {
            return Err(ChatError::EmptyPrompt);
        }
        if self.attachments.len() > MOST_ATTACHMENTS {
            return Err(ChatError::TooManyAttachments(MOST_ATTACHMENTS));
        }
        let mut attachments = Vec::new();
        for sent in self.attachments {
            let name: String = sent.name.chars().take(LONGEST_NAME).collect();
            let bytes = match read(contents, &sent.hash).await {
                Err(HelperError::Store(StoreError::ContentMissing(_))) => {
                    return Err(ChatError::ContentMissing(name));
                }
                other => other?,
            };
            match check_file(&bytes) {
                Ok(mime_type) => attachments.push(Attachment {
                    hash: sent.hash,
                    name,
                    mime_type: mime_type.to_string(),
                    size: i64::try_from(bytes.len()).unwrap_or(i64::MAX),
                }),
                Err(reason) => return Err(ChatError::BadAttachment { name, reason }),
            }
        }
        Ok(Prompt {
            text: self.text,
            attachments,
        })
    }
}

impl Prompt {
    /// The prompt as ACP content: its text first, then each attachment.
    pub async fn content(&self, contents: &Arc<ContentStore>) -> Result<Vec<Value>, HelperError> {
        let mut blocks = Vec::new();
        if !self.text.trim().is_empty() {
            blocks.push(json!({ "type": "text", "text": self.text }));
        }
        for attachment in &self.attachments {
            let bytes = read(contents, &attachment.hash).await?;
            if let Some(mime_type) = image_type(&bytes) {
                blocks.push(image_block(mime_type, &STANDARD.encode(&bytes)));
            } else if let Some(text) = as_text(&bytes) {
                blocks.push(text_block(&attachment.name, text));
            }
        }
        Ok(blocks)
    }
}

async fn read(contents: &Arc<ContentStore>, hash: &str) -> Result<Vec<u8>, HelperError> {
    let contents = Arc::clone(contents);
    let hash = hash.to_string();
    let bytes = tokio::task::spawn_blocking(move || contents.read(&hash))
        .await
        .map_err(HelperError::Task)??;
    Ok(bytes)
}
