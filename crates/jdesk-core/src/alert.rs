//! Which news of a chat becomes a Windows alert, and what the alert says.

use std::collections::BTreeSet;

use crate::change::RequestKind;
use crate::chat::Alert;
use crate::record::{Chat, ChatStatus, SegmentSource, TurnStatus};
use crate::settings::AlertSettings;

const LONGEST_TITLE: usize = 80;
const LONGEST_LINE: usize = 160;
/// How many chats an alert about several of them names.
const MOST_NAMED: usize = 3;
/// What the interface calls a chat with no title.
const NO_TITLE: &str = "New chat";

/// News of one chat, as it came.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct News {
    pub chat_id: String,
    pub alert: Alert,
    /// The chats that were on screen in a focused window when it came.
    pub on_screen: BTreeSet<String>,
}

/// A chat with its news, oldest first, and the chat that started it.
#[derive(Debug, Clone, PartialEq)]
pub struct ChatNews {
    pub chat: Chat,
    pub parent: Option<Chat>,
    pub news: Vec<News>,
}

/// What an alert says, and the chat that a click opens. An alert about several chats opens the Desk.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AlertText {
    pub title: String,
    pub line: String,
    pub chat_id: Option<String>,
}

/// The one alert for news that came close together. `None` when nobody has to be told. `on_screen` has the chats that
/// are on screen in a focused window now.
pub fn alert_text(
    chats: &[ChatNews],
    settings: &AlertSettings,
    on_screen: &BTreeSet<String>,
) -> Option<AlertText> {
    let mut alerts: Vec<AlertText> = chats
        .iter()
        .filter_map(|chat| text_of_chat(chat, settings, on_screen))
        .collect();
    if alerts.len() < 2 {
        return alerts.pop();
    }
    let mut lines: Vec<String> = alerts
        .iter()
        .take(MOST_NAMED)
        .map(|alert| format!("{}: {}", alert.title, alert.line))
        .collect();
    if alerts.len() > MOST_NAMED {
        lines.push(format!("{} more", alerts.len() - MOST_NAMED));
    }
    Some(AlertText {
        title: format!("{} chats", alerts.len()),
        line: lines.join("\n"),
        chat_id: None,
    })
}

fn text_of_chat(
    chat_news: &ChatNews,
    settings: &AlertSettings,
    on_screen: &BTreeSet<String>,
) -> Option<AlertText> {
    let ChatNews { chat, parent, news } = chat_news;
    // Another program runs a chat that is only read.
    if chat.source != SegmentSource::Live {
        return None;
    }
    let wanted = news.iter().filter(|news| {
        is_wanted(&news.alert, chat, settings)
            && !is_seen(chat, &news.on_screen)
            && !is_seen(chat, on_screen)
    });
    // A question can outlive its turn, so it wins over the end of the turn that came after it.
    let newest = wanted.max_by_key(|news| matches!(news.alert, Alert::AnswerNeeded(_)))?;
    let mut line = line_of(&newest.alert).to_string();
    if let Some(parent) = parent {
        line = format!("{line}. Started by {}", title_of(parent));
    }
    Some(AlertText {
        title: title_of(chat),
        line: plain_text(&line, LONGEST_LINE),
        chat_id: Some(chat.id.clone()),
    })
}

/// A chat shows the requests of the chats that it started, too.
fn is_seen(chat: &Chat, on_screen: &BTreeSet<String>) -> bool {
    let parent = chat.parent_chat_id.as_ref();
    on_screen.contains(&chat.id) || parent.is_some_and(|parent| on_screen.contains(parent))
}

fn is_wanted(alert: &Alert, chat: &Chat, settings: &AlertSettings) -> bool {
    let tells_that_it_waits =
        settings.needs_answer && matches!(chat.state, ChatStatus::Approval | ChatStatus::Question);
    if let Alert::AnswerNeeded(_) = alert {
        return tells_that_it_waits;
    }
    if chat.parent_chat_id.is_some() {
        return false;
    }
    match alert {
        // A question that outlives its turn has an alert of its own.
        Alert::TurnEnded(TurnStatus::Ended) => settings.finished && !tells_that_it_waits,
        Alert::BackgroundCommandEnded => settings.finished,
        Alert::TurnEnded(TurnStatus::Cancelled) => false,
        _ => settings.failed,
    }
}

fn line_of(alert: &Alert) -> &'static str {
    match alert {
        Alert::AnswerNeeded(RequestKind::Approval) => "Needs approval",
        Alert::AnswerNeeded(RequestKind::Question) => "Has a question",
        Alert::TurnEnded(TurnStatus::Ended) => "Finished",
        Alert::TurnEnded(_) => "Failed",
        Alert::TurnStalled => "Stalled",
        Alert::StartFailed => "Could not start",
        Alert::AgentStopped => "The agent stopped",
        Alert::BackgroundCommandEnded => "Background work finished",
    }
}

fn title_of(chat: &Chat) -> String {
    let titles = [&chat.title_by_user, &chat.title];
    let title = titles
        .into_iter()
        .flatten()
        .map(|title| plain_text(title, LONGEST_TITLE))
        .find(|title| !title.is_empty());
    title.unwrap_or_else(|| NO_TITLE.to_string())
}

/// The text on one line of `longest` characters at most, with no character that hides or turns around what is beside it.
fn plain_text(text: &str, longest: usize) -> String {
    let words: String = text
        .chars()
        .map(|character| if is_unseen(character) { ' ' } else { character })
        .collect();
    let line = words.split_whitespace().collect::<Vec<_>>().join(" ");
    if line.chars().count() <= longest {
        return line;
    }
    let start: String = line.chars().take(longest - 1).collect();
    format!("{}…", start.trim_end())
}

/// Control characters, the marks that change the direction of text, and two that XML does not allow.
fn is_unseen(character: char) -> bool {
    character.is_control()
        || matches!(
            character,
            '\u{200b}' | '\u{200e}' | '\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2060}'..='\u{2069}' | '\u{feff}' | '\u{fffe}' | '\u{ffff}'
        )
}

#[cfg(test)]
mod tests {
    use proptest::prelude::*;
    use serde_json::json;

    use super::*;

    const ALL_ON: AlertSettings = AlertSettings {
        needs_answer: true,
        finished: true,
        failed: true,
    };
    const APPROVAL: Alert = Alert::AnswerNeeded(RequestKind::Approval);
    const QUESTION: Alert = Alert::AnswerNeeded(RequestKind::Question);
    const ENDED: Alert = Alert::TurnEnded(TurnStatus::Ended);

    fn chat(id: &str, state: ChatStatus) -> Chat {
        let row = json!({
            "id": id, "folder": "/work", "title": format!("Chat {id}"), "origin": "jdesk", "trace_whole": true,
            "seen_change": 0, "state": state, "queue_held": false, "source": "live", "is_shared": false, "agents": [], "queue": [], "generation": 0,
            "created_at": 1, "last_activity_at": 1, "activity_change": 1, "change": 1, "extra": {},
        });
        serde_json::from_value(row).unwrap()
    }

    fn with_news(chat: Chat, alerts: &[Alert]) -> ChatNews {
        let news = alerts.iter().map(|alert| News {
            chat_id: chat.id.clone(),
            alert: alert.clone(),
            on_screen: BTreeSet::new(),
        });
        ChatNews {
            news: news.collect(),
            chat,
            parent: None,
        }
    }

    fn line(chat: &ChatNews, settings: &AlertSettings) -> Option<String> {
        alert_text(std::slice::from_ref(chat), settings, &BTreeSet::new()).map(|text| text.line)
    }

    fn screen(chat_id: &str) -> BTreeSet<String> {
        BTreeSet::from([chat_id.to_string()])
    }

    #[test]
    fn each_switch_turns_off_its_own_alerts_only() {
        let waits = with_news(chat("a", ChatStatus::Approval), &[APPROVAL]);
        let ended = with_news(chat("a", ChatStatus::Idle), &[ENDED]);
        let background = with_news(
            chat("a", ChatStatus::Idle),
            &[Alert::BackgroundCommandEnded],
        );
        let failures = [
            Alert::TurnEnded(TurnStatus::Failed),
            Alert::TurnStalled,
            Alert::StartFailed,
            Alert::AgentStopped,
        ]
        .map(|alert| with_news(chat("a", ChatStatus::Idle), &[alert]));

        for on in ["needs_answer", "finished", "failed"] {
            let settings = AlertSettings {
                needs_answer: on == "needs_answer",
                finished: on == "finished",
                failed: on == "failed",
            };
            assert_eq!(line(&waits, &settings).is_some(), on == "needs_answer");
            assert_eq!(line(&ended, &settings).is_some(), on == "finished");
            assert_eq!(line(&background, &settings).is_some(), on == "finished");
            for failure in &failures {
                assert_eq!(line(failure, &settings).is_some(), on == "failed");
            }
        }
    }

    #[test]
    fn a_cancelled_turn_and_a_chat_that_is_only_read_give_no_alert() {
        let cancelled = [Alert::TurnEnded(TurnStatus::Cancelled)];
        let cancelled = with_news(chat("a", ChatStatus::Idle), &cancelled);
        assert_eq!(line(&cancelled, &ALL_ON), None);
        for source in [SegmentSource::Read, SegmentSource::Load] {
            let read = Chat {
                source,
                ..chat("a", ChatStatus::Idle)
            };
            assert_eq!(line(&with_news(read, &[ENDED]), &ALL_ON), None);
        }
    }

    #[test]
    fn a_chat_that_was_or_is_on_screen_gives_no_alert() {
        let mut ended = with_news(chat("a", ChatStatus::Idle), &[ENDED]);
        assert_eq!(
            alert_text(std::slice::from_ref(&ended), &ALL_ON, &screen("a")),
            None
        );
        let other = alert_text(std::slice::from_ref(&ended), &ALL_ON, &screen("b"));
        assert_eq!(other.unwrap().chat_id.as_deref(), Some("a"));
        ended.news[0].on_screen = screen("a");
        assert_eq!(line(&ended, &ALL_ON), None);
    }

    #[test]
    fn a_child_tells_only_that_it_needs_an_answer_and_names_its_parent() {
        let child = |state| Chat {
            parent_chat_id: Some("parent".to_string()),
            ..chat("child", state)
        };
        let mut asks = with_news(child(ChatStatus::Question), &[QUESTION]);
        asks.parent = Some(chat("parent", ChatStatus::Question));
        let text = alert_text(std::slice::from_ref(&asks), &ALL_ON, &BTreeSet::new()).unwrap();
        assert_eq!(text.title, "Chat child");
        assert_eq!(text.line, "Has a question. Started by Chat parent");
        assert_eq!(
            alert_text(std::slice::from_ref(&asks), &ALL_ON, &screen("parent")),
            None
        );
        for alert in [ENDED, Alert::AgentStopped] {
            let ended = with_news(child(ChatStatus::Idle), &[alert]);
            assert_eq!(line(&ended, &ALL_ON), None);
        }
    }

    #[test]
    fn a_question_wins_over_the_end_of_its_turn_until_it_is_answered() {
        let news = [QUESTION, ENDED];
        let stands = with_news(chat("a", ChatStatus::Question), &news);
        assert_eq!(line(&stands, &ALL_ON).as_deref(), Some("Has a question"));
        let told_before = with_news(chat("a", ChatStatus::Question), &[ENDED]);
        assert_eq!(line(&told_before, &ALL_ON), None);
        let answered = with_news(chat("a", ChatStatus::Idle), &news);
        assert_eq!(line(&answered, &ALL_ON).as_deref(), Some("Finished"));
    }

    #[test]
    fn several_chats_become_one_alert_that_opens_the_desk() {
        let chats: Vec<ChatNews> = ["a", "b", "c", "d", "e"]
            .map(|id| with_news(chat(id, ChatStatus::Idle), &[ENDED]))
            .to_vec();
        let text = alert_text(&chats, &ALL_ON, &screen("e")).unwrap();
        assert_eq!(text.title, "4 chats");
        assert_eq!(
            text.line,
            "Chat a: Finished\nChat b: Finished\nChat c: Finished\n1 more"
        );
        assert_eq!(text.chat_id, None);
    }

    #[test]
    fn a_title_with_nothing_to_see_counts_as_none() {
        let blank = Chat {
            title: Some("\u{202e}\n \u{200b}".to_string()),
            ..chat("a", ChatStatus::Idle)
        };
        assert_eq!(title_of(&blank), NO_TITLE);
        let named = Chat {
            title_by_user: Some(" Shed\r\nroof ".to_string()),
            ..blank
        };
        assert_eq!(title_of(&named), "Shed roof");
    }

    proptest! {
        #[test]
        fn any_text_becomes_one_line_that_fits(text in "(?s)[\u{202e}\n\r]{0,3}.{0,200}") {
            let line = plain_text(&text, LONGEST_TITLE);
            prop_assert!(line.chars().count() <= LONGEST_TITLE);
            prop_assert!(!line.chars().any(is_unseen));
        }
    }
}
