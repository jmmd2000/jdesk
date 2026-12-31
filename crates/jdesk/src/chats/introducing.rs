//! Tells an agent about jdesk in a session that was opened without the present introduction.

use jdesk_core::change::Change;
use jdesk_core::chat::Event;
use jdesk_core::introduction::late_introduction;
use jdesk_core::record::Role;
use sha2::{Digest, Sha256};

use crate::random::hexadecimal;

/// Whether the session of an agent that is awake has the introduction.
#[derive(Debug)]
pub struct Introducing {
    text: String,
    state: State,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum State {
    Needed,
    /// It went out with a prompt that the agent has not taken yet.
    Sent,
    /// It went with a message for the turn that runs. The agent says things of that turn before it takes the message.
    SentIntoTurn,
    Done,
}

/// What `segment.introduction` holds for a session that has this text.
pub fn hash_of(introduction: &str) -> String {
    hexadecimal(&Sha256::digest(introduction))
}

pub fn is_command(prompt: &str) -> bool {
    prompt.trim_start().starts_with('/')
}

impl Introducing {
    /// `known` is the hash of the introduction that the session has.
    pub fn new(text: String, known: Option<&str>) -> Introducing {
        let state = match known {
            Some(known) if known == hash_of(&text) => State::Done,
            _ => State::Needed,
        };
        Introducing { text, state }
    }

    pub fn text(&self) -> &str {
        &self.text
    }

    /// The session is new, so the request that opened it had the text.
    pub fn note_new_session(&mut self) {
        self.state = State::Done;
    }

    /// The block that goes in front of this prompt. `None` when the session needs none.
    pub fn block_for(&mut self, prompt: &str) -> Option<String> {
        // Agents look for a command of their own only at the start of the first block.
        if self.state == State::Done || is_command(prompt) {
            return None;
        }
        self.state = State::Sent;
        Some(late_introduction(&self.text))
    }

    /// The block that goes in front of a message for the turn that runs. A block that went with the turn's own prompt is
    /// enough.
    pub fn block_for_turn(&mut self) -> Option<String> {
        if self.state != State::Needed {
            return None;
        }
        self.state = State::SentIntoTurn;
        Some(late_introduction(&self.text))
    }

    /// Takes note of what became of a message for the turn. Gives true when the agent has the text now.
    pub fn note_message(&mut self, was_taken: bool) -> bool {
        if self.state != State::SentIntoTurn {
            return false;
        }
        self.state = match was_taken {
            true => State::Done,
            false => State::Needed,
        };
        was_taken
    }

    /// Gives true once, when the event shows that the agent has taken the prompt with the text.
    pub fn hear(&mut self, event: &Event, session_id: &str) -> bool {
        if self.state != State::Sent {
            return false;
        }
        let is_taken = match event {
            Event::Update { changes, .. } => {
                changes.iter().any(|change| is_work(change, session_id))
            }
            Event::TurnEnded { end, .. } => {
                end.error.is_none() && end.stop_reason.as_deref() != Some("cancelled")
            }
            _ => false,
        };
        if is_taken {
            self.state = State::Done;
        } else if matches!(event, Event::TurnEnded { .. }) {
            self.state = State::Needed;
        }
        is_taken
    }
}

/// Whether the change is something that the main agent said or did.
fn is_work(change: &Change, session_id: &str) -> bool {
    match change {
        Change::Message(piece) => piece.role != Role::User && piece.session_id == session_id,
        Change::ToolCall(call) => call.session_id == session_id,
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use jdesk_core::change::{MessagePiece, PromptEnd};
    use jdesk_core::line::LinePlace;

    use super::*;

    fn line() -> LinePlace {
        LinePlace {
            segment_id: "s".to_string(),
            number: 1,
        }
    }

    fn says(session_id: &str) -> Event {
        let piece = MessagePiece {
            session_id: session_id.to_string(),
            role: Role::Agent,
            agent_message_id: None,
            text: "Twelve.".to_string(),
            image: None,
            other_content: None,
            extra: serde_json::Map::new(),
        };
        Event::Update {
            process: 1,
            line: line(),
            changes: vec![Change::Message(piece)],
        }
    }

    fn ends(stop_reason: Option<&str>, error: Option<&str>) -> Event {
        Event::TurnEnded {
            process: 1,
            line: line(),
            end: PromptEnd {
                stop_reason: stop_reason.map(str::to_string),
                error: error.map(str::to_string),
                ..PromptEnd::default()
            },
        }
    }

    fn sent() -> Introducing {
        let mut introducing = Introducing::new("About.".to_string(), Some("older"));
        assert!(introducing.block_for("Count").is_some());
        introducing
    }

    #[test]
    fn a_prompt_that_the_agent_did_not_take_is_followed_by_one_that_tells_it_again() {
        for end in [
            ends(None, Some("Overloaded")),
            ends(Some("cancelled"), None),
        ] {
            let mut introducing = sent();
            // A subagent of an earlier turn may still be at work.
            assert!(!introducing.hear(&says("subagent"), "main"));
            assert!(!introducing.hear(&end, "main"));
            assert!(introducing.block_for("Count").is_some());
        }
    }

    #[test]
    fn a_prompt_that_the_agent_took_is_the_last_that_tells_it() {
        for event in [says("main"), ends(Some("end_turn"), None)] {
            let mut introducing = sent();
            assert!(introducing.hear(&event, "main"));
            assert!(!introducing.hear(&ends(None, Some("Overloaded")), "main"));
            assert_eq!(introducing.block_for("Count"), None);
        }
    }

    #[test]
    fn a_command_goes_alone_and_the_next_prompt_tells() {
        let mut introducing = Introducing::new("About.".to_string(), None);
        assert_eq!(introducing.block_for("/compact"), None);
        assert!(!introducing.hear(&ends(Some("end_turn"), None), "main"));
        assert!(introducing.block_for("Count").is_some());
    }
}
