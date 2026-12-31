//! Leaves out of a session's history what its chat has already, so that no message is there twice.
//!
//! jdesk's own turns stand in the history beside those of other programs. An agent gives a message and a tool call the
//! same ID there as it did while the turn ran. A prompt has no such ID, so it goes by what follows it, and by its text
//! when nothing does.

use std::collections::{BTreeMap, BTreeSet};

use crate::agent::{Agent, Translated};
use crate::change::{Change, MessagePiece};
use crate::line::{LinePlace, RawLine, SentRequests};
use crate::record::Role;

/// What a chat has of one session.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct KnownItems {
    /// The text of each message and thought by the agent's ID, and an empty one for each tool call, of the turns that ran
    /// in jdesk.
    pub own: BTreeMap<String, String>,
    /// The same of the turns that were read.
    pub read: BTreeMap<String, String>,
    /// The prompts sent from jdesk whose turn did not end well. The history may have nothing after one.
    pub cut_prompts: BTreeSet<String>,
}

/// How far an ID of the agent can be relied on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IDs {
    Unique,
    /// They count the steps of a session, so another message can have the same one. The text has to be the same too.
    Steps,
}

/// What a history has that its chat does not.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct News {
    pub updates: Vec<String>,
    /// Whether there is anything for the thread among them.
    pub has_messages: bool,
}

/// A prompt with everything up to the next one.
#[derive(Default)]
struct Stretch {
    lines: Vec<Line>,
    prompt: Option<String>,
    prompt_id: Option<String>,
    /// The text of each item, as in `KnownItems`.
    items: BTreeMap<String, String>,
}

struct Line {
    text: String,
    kind: LineKind,
}

enum LineKind {
    Prompt,
    Item(String),
    /// Part of the thread, with no ID to know it by.
    Unnamed,
    Title,
    Other,
}

/// `updates` are the `session/update` lines of a history, and `agent` must have heard nothing yet.
pub fn leave_out_known(
    agent: &dyn Agent,
    session_id: &str,
    updates: &[String],
    known: &KnownItems,
    ids: IDs,
) -> News {
    let mut news = News::default();
    let mut was_own = false;
    for stretch in stretches(agent, session_id, updates) {
        let is_own = stretch.is_own(agent, known, ids, was_own);
        was_own = is_own;
        let has_known = stretch.has_any_of(&known.read, ids);
        for line in stretch.lines {
            let is_new = match &line.kind {
                LineKind::Title => true,
                _ if is_own => false,
                LineKind::Prompt => !has_known,
                LineKind::Item(id) => !is_known(&known.read, id, &stretch.items[id], ids),
                LineKind::Unnamed | LineKind::Other => !has_known,
            };
            if is_new {
                news.has_messages |= !matches!(line.kind, LineKind::Title | LineKind::Other);
                news.updates.push(line.text);
            }
        }
    }
    news
}

impl Stretch {
    fn is_own(&self, agent: &dyn Agent, known: &KnownItems, ids: IDs, follows_own: bool) -> bool {
        if self.has_any_of(&known.own, ids) {
            return true;
        }
        let Some(prompt) = self.prompt.as_deref().filter(|_| self.items.is_empty()) else {
            return false;
        };
        known.cut_prompts.contains(prompt.trim()) || (follows_own && agent.marks_cancel(prompt))
    }

    fn has_any_of(&self, known: &BTreeMap<String, String>, ids: IDs) -> bool {
        let has_prompt = self
            .prompt_id
            .as_ref()
            .is_some_and(|id| known.contains_key(id));
        let mut items = self.items.iter();
        has_prompt || items.any(|(id, text)| is_known(known, id, text, ids))
    }
}

fn is_known(known: &BTreeMap<String, String>, id: &str, text: &str, ids: IDs) -> bool {
    known.get(id).is_some_and(|stored| match ids {
        IDs::Unique => true,
        // A long text is stored up to a limit.
        IDs::Steps => text.trim().starts_with(stored.trim()),
    })
}

fn stretches(agent: &dyn Agent, session_id: &str, updates: &[String]) -> Vec<Stretch> {
    let mut stretches = vec![Stretch::default()];
    let mut is_in_prompt = false;
    for (number, text) in (0..).zip(updates) {
        let place = LinePlace {
            segment_id: String::new(),
            number,
        };
        let line = RawLine::new(place, text);
        let changes = match agent.translate(&line, &SentRequests::default()) {
            Translated::Update(changes) => changes,
            _ => Vec::new(),
        };
        let prompt = changes.iter().find_map(|change| match change {
            Change::Message(piece) if is_prompt(piece, session_id) => Some(piece),
            _ => None,
        });
        if let Some(piece) = prompt {
            let newest = stretches.last();
            let goes_on = is_in_prompt
                && newest.is_some_and(|newest| newest.prompt_id == piece.agent_message_id);
            if !goes_on {
                stretches.push(Stretch {
                    prompt_id: piece.agent_message_id.clone(),
                    ..Stretch::default()
                });
            }
        }
        let Some(stretch) = stretches.last_mut() else {
            continue;
        };
        let kind = match prompt {
            Some(piece) => {
                stretch.prompt.get_or_insert_default().push_str(&piece.text);
                LineKind::Prompt
            }
            None => stretch.note(&changes),
        };
        is_in_prompt = match kind {
            LineKind::Prompt => true,
            LineKind::Item(_) | LineKind::Unnamed => false,
            LineKind::Title | LineKind::Other => is_in_prompt,
        };
        let text = text.clone();
        stretch.lines.push(Line { text, kind });
    }
    stretches
}

fn is_prompt(piece: &MessagePiece, session_id: &str) -> bool {
    piece.role == Role::User && piece.session_id == session_id
}

impl Stretch {
    /// Takes in a line that is no prompt.
    fn note(&mut self, changes: &[Change]) -> LineKind {
        for change in changes {
            match change {
                Change::Message(MessagePiece {
                    agent_message_id: Some(id),
                    text,
                    role,
                    ..
                }) => {
                    let key = item_key(id, *role);
                    self.items.entry(key.clone()).or_default().push_str(text);
                    return LineKind::Item(key);
                }
                Change::ToolCall(call) => {
                    let id = call.key().agent_tool_id;
                    self.items.entry(id.clone()).or_default();
                    return LineKind::Item(id);
                }
                Change::Message(_) | Change::Subagent(_) | Change::QuestionStands(_) => {
                    return LineKind::Unnamed;
                }
                Change::Title(_) => return LineKind::Title,
                _ => {}
            }
        }
        LineKind::Other
    }
}

/// A message and the thought before it can have the same ID.
pub fn item_key(id: &str, role: Role) -> String {
    match role {
        Role::Thought => format!("{id} thought"),
        _ => id.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use serde_json::{Value, json};

    use super::*;
    use crate::claude::ClaudeAgent;
    use crate::testing::update_line;

    fn agent() -> ClaudeAgent {
        ClaudeAgent::new(crate::claude::command(Path::new("")))
    }

    fn message(kind: &str, id: Option<&str>, text: &str) -> String {
        let content = json!({ "type": "text", "text": text });
        let mut update = json!({ "sessionUpdate": kind, "content": content });
        if let Some(id) = id {
            update["messageId"] = json!(id);
        }
        update_line("main", update).to_string()
    }

    fn asks(id: Option<&str>, text: &str) -> String {
        message("user_message_chunk", id, text)
    }

    fn says(id: &str, text: &str) -> String {
        message("agent_message_chunk", Some(id), text)
    }

    fn items(items: &[(&str, &str)]) -> BTreeMap<String, String> {
        let owned = |(id, text): &(&str, &str)| (id.to_string(), text.to_string());
        items.iter().map(owned).collect()
    }

    fn texts(news: &News) -> Vec<String> {
        let text = |line: &String| {
            let line: Value = serde_json::from_str(line).unwrap();
            let text = line["params"]["update"]["content"]["text"].as_str();
            text.unwrap().to_string()
        };
        news.updates.iter().map(text).collect()
    }

    #[test]
    fn a_turn_of_jdesk_is_left_out_whole_and_those_around_it_stay() {
        let history = [
            asks(Some("1"), "How deep?"),
            says("a", "Two metres."),
            asks(Some("2"), "And the other end?"),
            says("b", "One "),
            says("b", "metre."),
            says("not recorded", "Or so."),
            asks(Some("3"), "And the middle?"),
            says("c", "Three."),
        ];
        let known = KnownItems {
            own: items(&[("b", "One metre.")]),
            ..KnownItems::default()
        };
        let news = leave_out_known(&agent(), "main", &history, &known, IDs::Unique);
        assert_eq!(
            texts(&news),
            ["How deep?", "Two metres.", "And the middle?", "Three."]
        );
        assert!(news.has_messages);
    }

    #[test]
    fn a_turn_that_was_read_in_part_gives_only_its_rest() {
        let history = [
            asks(Some("1"), "How deep?"),
            says("a", "Two metres."),
            says("b", "It is murky."),
        ];
        let known = KnownItems {
            read: items(&[("1", "How deep?"), ("a", "Two metres.")]),
            ..KnownItems::default()
        };
        let news = leave_out_known(&agent(), "main", &history, &known, IDs::Unique);
        assert_eq!(texts(&news), ["It is murky."]);
        let all = KnownItems {
            read: items(&[("1", ""), ("a", ""), ("b", "")]),
            ..KnownItems::default()
        };
        let news = leave_out_known(&agent(), "main", &history, &all, IDs::Unique);
        assert_eq!(news, News::default());
    }

    #[test]
    fn a_cancelled_prompt_and_its_mark_are_left_out_and_the_same_words_with_an_answer_stay() {
        let known = KnownItems {
            cut_prompts: BTreeSet::from(["Drain it.".to_string()]),
            ..KnownItems::default()
        };
        let mark = asks(Some("2"), "[Request interrupted by user]");
        let history = [
            asks(Some("1"), "Drain it."),
            mark.clone(),
            asks(Some("3"), "Drain it."),
            says("a", "Drained."),
            mark,
        ];
        let news = leave_out_known(&agent(), "main", &history, &known, IDs::Unique);
        let kept = ["Drain it.", "Drained.", "[Request interrupted by user]"];
        assert_eq!(texts(&news), kept);
    }

    #[test]
    fn a_step_with_another_text_is_another_message() {
        let known = KnownItems {
            own: items(&[("step-1", "Two metres.")]),
            ..KnownItems::default()
        };
        let history = [
            asks(None, "How deep?"),
            says("step-1", "\n\nTwo metres."),
            asks(None, "How wide?"),
            says("step-1", "Nine metres."),
        ];
        let news = leave_out_known(&agent(), "main", &history, &known, IDs::Steps);
        assert_eq!(texts(&news), ["How wide?", "Nine metres."]);
    }
}
