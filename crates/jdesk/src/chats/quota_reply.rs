//! Reads how much of a plan is used out of an agent's reply, for an agent that only tells it when it is asked.

use jdesk_core::agent::Agent;
use jdesk_core::change::Change;
use jdesk_core::chat::Event;
use jdesk_core::quota::MeterNews;
use jdesk_core::record::Role;

/// The reply to the agent's own quota command, as far as it has come. The user sent the command as a prompt.
#[derive(Debug, Default)]
pub struct QuotaReply {
    text: Option<String>,
}

impl QuotaReply {
    /// Call it with each prompt that goes to the agent.
    pub fn note_prompt(&mut self, agent: &dyn Agent, prompt: &str) {
        let asks_for_quota = agent.quota_command() == Some(prompt.trim());
        self.text = asks_for_quota.then(String::new);
    }

    /// Gives the plan's meters once the whole reply is there.
    pub fn hear(&mut self, agent: &dyn Agent, event: &Event) -> Option<Vec<MeterNews>> {
        match event {
            Event::Update { changes, .. } => {
                let text = self.text.as_mut()?;
                text.push_str(&said_by_agent(changes));
                None
            }
            Event::TurnEnded { .. } => agent.quota_from_text(&self.text.take()?),
            _ => None,
        }
    }
}

/// The text of the agent's messages in these changes.
pub fn said_by_agent(changes: &[Change]) -> String {
    let texts = changes.iter().filter_map(|change| match change {
        Change::Message(piece) if piece.role == Role::Agent => Some(piece.text.as_str()),
        _ => None,
    });
    texts.collect()
}
