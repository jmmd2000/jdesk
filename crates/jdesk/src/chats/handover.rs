//! The text that a chat takes with it to another agent. The user sees it before it can go anywhere.

use jdesk_core::api::HandoverPreview;
use jdesk_core::handover::{LONGEST_HANDOVER, Reason, handover_text};
use jdesk_core::record::Agent;
use jdesk_core::secrets::count_hidden;
use jdesk_store::ResumePoint;
use sha2::{Digest, Sha256};

use super::Services;
use crate::error::HelperError;
use crate::random::hexadecimal;

/// The agent that a chat is handed over to.
pub struct NewAgent {
    pub agent: Agent,
    /// The agent's own choice when there is none.
    pub model: Option<String>,
}

/// Builds the text from what the chat has had up to now.
pub async fn preview(
    services: &Services,
    chat: &ResumePoint,
    agent: Agent,
) -> Result<HandoverPreview, HelperError> {
    let id = chat.chat.id.clone();
    let past = services
        .readers
        .read(move |reader| reader.past(&id, LONGEST_HANDOVER))
        .await?;
    // A chat in which nothing was said may still have a summary that waits for its first prompt.
    let text = handover_text(Reason::OtherAgent, &past)
        .or_else(|| chat.segment.handover_text.clone())
        .unwrap_or_default();
    let shown = format!("{} {text}", agent.name());
    Ok(HandoverPreview {
        hidden_count: count_hidden(&text),
        preview_id: hexadecimal(&Sha256::digest(shown)),
        text,
    })
}
