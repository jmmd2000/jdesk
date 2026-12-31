//! The text that tells a new session what was said before it.

use crate::record::Role;
use crate::secrets::hide_secrets;

/// The most bytes that the messages in the text take together.
pub const LONGEST_HANDOVER: usize = 32 * 1024;
/// The most bytes of one message.
const LONGEST_MESSAGE: usize = 8 * 1024;

const SESSION_GONE: &str = "This chat had an earlier session, which can't be opened again. \
This is what was said last in it, with the oldest first. Go on from here with the next message.";
const OTHER_AGENT: &str = "This chat was started with another agent. \
This is what was said last in it, with the oldest first. Go on from here with the next message.";
const SUMMARY: &str = "A summary of the work so far:";
const LEFT_OUT: &str = "(Earlier messages are left out.)";
const CUT: &str = "(The rest of this message is left out.)";
const END: &str = "(End of the earlier session.)";

/// A message of the user or of the agent.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Said {
    pub role: Role,
    pub text: String,
}

/// What a chat has had so far.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Past {
    /// The chat's newest summary.
    pub summary: Option<String>,
    /// Oldest first.
    pub messages: Vec<Said>,
}

/// Why a new session goes on with the chat.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reason {
    SessionGone,
    OtherAgent,
}

/// Builds the text from the chat's summary and the newest messages that fit, with secrets hidden. `None` when nothing was
/// said.
pub fn handover_text(reason: Reason, past: &Past) -> Option<String> {
    let mut parts = Vec::new();
    let mut bytes = 0;
    let mut has_left_out = false;
    for message in past.messages.iter().rev() {
        let text = hide_secrets(message.text.trim());
        if text.is_empty() {
            continue;
        }
        let part = format!("{}:\n{}", speaker(message.role), shortened(&text));
        bytes += part.len();
        if bytes > LONGEST_HANDOVER {
            has_left_out = true;
            break;
        }
        parts.push(part);
    }
    if parts.is_empty() {
        return None;
    }
    if has_left_out {
        parts.push(LEFT_OUT.to_string());
    }
    if let Some(summary) = &past.summary {
        parts.push(format!("{SUMMARY}\n{}", shortened(&hide_secrets(summary))));
    }
    let start = match reason {
        Reason::SessionGone => SESSION_GONE,
        Reason::OtherAgent => OTHER_AGENT,
    };
    parts.push(start.to_string());
    parts.reverse();
    parts.push(END.to_string());
    Some(parts.join("\n\n"))
}

fn speaker(role: Role) -> &'static str {
    match role {
        Role::User => "User",
        _ => "Agent",
    }
}

fn shortened(text: &str) -> String {
    if text.len() <= LONGEST_MESSAGE {
        return text.to_string();
    }
    let start = &text[..text.floor_char_boundary(LONGEST_MESSAGE)];
    format!("{start}\n{CUT}")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn said(role: Role, text: &str) -> Said {
        Said {
            role,
            text: text.to_string(),
        }
    }

    #[test]
    fn has_the_messages_in_order_with_who_said_them() {
        let mut past = Past {
            summary: None,
            messages: vec![
                said(Role::User, "How many plants?"),
                said(Role::Agent, "Twelve. NOTES_TOKEN=abc is set.\n"),
                said(Role::Agent, " "),
            ],
        };
        let text = handover_text(Reason::SessionGone, &past).unwrap();
        let talk = "User:\nHow many plants?\n\nAgent:\nTwelve. NOTES_TOKEN=[secret hidden] is set.";
        assert_eq!(text, format!("{SESSION_GONE}\n\n{talk}\n\n{END}"));

        past.summary = Some("## Done\nTwelve plants.".to_string());
        let text = handover_text(Reason::OtherAgent, &past).unwrap();
        let summary = format!("{SUMMARY}\n## Done\nTwelve plants.");
        assert_eq!(
            text,
            format!("{OTHER_AGENT}\n\n{summary}\n\n{talk}\n\n{END}")
        );

        past.messages.drain(..2);
        assert_eq!(handover_text(Reason::OtherAgent, &past), None);
    }

    #[test]
    fn leaves_out_the_oldest_when_the_rest_fills_it() {
        let long = "é".repeat(LONGEST_MESSAGE);
        let mut messages = vec![said(Role::User, "The first of all")];
        messages.extend((0..6).map(|_| said(Role::Agent, &long)));
        messages.push(said(Role::User, "The last of all"));
        let past = Past {
            summary: None,
            messages,
        };
        let text = handover_text(Reason::OtherAgent, &past).unwrap();
        assert!(text.len() < LONGEST_HANDOVER + 1024);
        assert!(text.contains(LEFT_OUT) && text.contains(CUT));
        assert!(text.contains("The last of all") && !text.contains("The first of all"));
    }
}
