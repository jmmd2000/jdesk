//! The text that tells a new session what was said before it.

use crate::record::Role;
use crate::secrets::hide_secrets;

/// The most bytes that the messages in the text take together.
pub const LONGEST_HANDOVER: usize = 32 * 1024;
/// The most bytes of one message.
const LONGEST_MESSAGE: usize = 8 * 1024;

const START: &str = "This chat had an earlier session, which can't be opened again. \
This is what was said last in it, with the oldest first. Go on from here with the next message.";
const LEFT_OUT: &str = "(Earlier messages are left out.)";
const CUT: &str = "(The rest of this message is left out.)";
const END: &str = "(End of the earlier session.)";

/// A message of the user or of the agent.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Said {
    pub role: Role,
    pub text: String,
}

/// Builds the text from a chat's messages, which come oldest first. The newest ones that fit are in it, with secrets
/// hidden. `None` when nothing was said.
pub fn handover_text(messages: &[Said]) -> Option<String> {
    let mut parts = Vec::new();
    let mut bytes = 0;
    let mut has_left_out = false;
    for message in messages.iter().rev() {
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
    parts.push(START.to_string());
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
        let messages = [
            said(Role::User, "How many plants?"),
            said(Role::Agent, "Twelve. NOTES_TOKEN=abc is set.\n"),
            said(Role::Agent, " "),
        ];
        let text = handover_text(&messages).unwrap();
        let talk = "User:\nHow many plants?\n\nAgent:\nTwelve. NOTES_TOKEN=[secret hidden] is set.";
        assert_eq!(text, format!("{START}\n\n{talk}\n\n{END}"));
        assert_eq!(handover_text(&[]), None);
        assert_eq!(handover_text(&messages[2..]), None);
    }

    #[test]
    fn leaves_out_the_oldest_when_the_rest_fills_it() {
        let long = "é".repeat(LONGEST_MESSAGE);
        let mut messages = vec![said(Role::User, "The first of all")];
        messages.extend((0..6).map(|_| said(Role::Agent, &long)));
        messages.push(said(Role::User, "The last of all"));
        let text = handover_text(&messages).unwrap();
        assert!(text.len() < LONGEST_HANDOVER + 1024);
        assert!(text.contains(LEFT_OUT) && text.contains(CUT));
        assert!(text.contains("The last of all") && !text.contains("The first of all"));
    }
}
