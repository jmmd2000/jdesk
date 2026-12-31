//! What the helper asks of Windows: to show an alert, and to stay awake while a chat works.

mod awake;
mod power_shell;
mod screens;

use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use jdesk_core::alert::{AlertText, ChatNews, News, alert_text};
use jdesk_core::chat::Alert;
use jdesk_core::settings::Settings;
use serde_json::{Value, json};
use tokio::sync::mpsc::{UnboundedReceiver, UnboundedSender, unbounded_channel};

use self::screens::Screens;
use crate::config::Instance;
use crate::error::HelperError;
use crate::log::Log;
use crate::readers::Readers;

pub use self::power_shell::PowerShell;
pub use self::screens::OnScreen;

const SHOW_ALERT: &str = include_str!("../../../../packaging/windows/show-alert.ps1");
/// The news of this long becomes one alert.
const JOIN_FOR: Duration = Duration::from_secs(3);
const LONGEST_REASON: usize = 100;

pub struct Windows {
    readers: Arc<Readers>,
    log: Arc<Log>,
    power_shell: PowerShell,
    links: Links,
    chosen: Mutex<Settings>,
    screens: Arc<Screens>,
    news: UnboundedSender<News>,
    /// Why the last alert was not shown.
    problem: Mutex<Option<String>>,
}

/// Where a click on an alert leads.
pub struct Links {
    /// The address of the interface.
    interface: String,
    /// The window shows the daily copy only.
    has_window: bool,
}

impl Links {
    pub fn new(instance: Instance, interface: String) -> Links {
        Links {
            interface,
            has_window: instance == Instance::Daily,
        }
    }

    /// What the script reads. It picks the window's link when the window is installed.
    fn message(&self, alert: &AlertText) -> Value {
        let place = match &alert.chat_id {
            Some(id) => format!("chat/{id}"),
            None => "desk".to_string(),
        };
        json!({
            "title": alert.title,
            "line": alert.line,
            "browser_link": format!("{}/{place}", self.interface),
            "window_link": self.has_window.then(|| format!("jdesk://open/{place}")),
        })
    }
}

impl Windows {
    /// The news goes to `show_alerts`.
    pub fn new(
        readers: Arc<Readers>,
        log: Arc<Log>,
        power_shell: PowerShell,
        links: Links,
        chosen: Settings,
    ) -> (Windows, UnboundedReceiver<News>) {
        let (news, received) = unbounded_channel();
        let windows = Windows {
            readers,
            log,
            power_shell,
            links,
            chosen: Mutex::new(chosen),
            screens: Arc::default(),
            news,
            problem: Mutex::new(None),
        };
        (windows, received)
    }

    /// Takes the settings that count from now on.
    pub fn choose(&self, settings: Settings) {
        *self.chosen.lock().unwrap_or_else(PoisonError::into_inner) = settings;
    }

    fn chosen(&self) -> Settings {
        let chosen = self.chosen.lock().unwrap_or_else(PoisonError::into_inner);
        chosen.clone()
    }

    /// The user looks at this chat until the result is dropped.
    pub fn show_on_screen(&self, chat_id: String) -> OnScreen {
        self.screens.show(chat_id)
    }

    /// Takes news of a chat, which may become an alert.
    pub fn tell(&self, chat_id: &str, alert: Alert) {
        // Nobody listens once the helper stops.
        let _ = self.news.send(News {
            chat_id: chat_id.to_string(),
            alert,
            on_screen: self.screens.chats(),
        });
    }

    /// Why alerts can't be sent, or `None` when they can or are all turned off.
    pub fn alerts_problem(&self) -> Option<String> {
        if !self.chosen().alerts.has_any() {
            return None;
        }
        if let Err(error) = self.power_shell.find() {
            return Some(error.to_string());
        }
        let problem = self.problem.lock().unwrap_or_else(PoisonError::into_inner);
        problem.clone()
    }

    /// Shows the alerts, one at a time, until the helper stops.
    pub async fn show_alerts(self: Arc<Self>, mut received: UnboundedReceiver<News>) {
        while let Some(first) = received.recv().await {
            tokio::time::sleep(JOIN_FOR).await;
            let mut all = vec![first];
            while let Ok(next) = received.try_recv() {
                all.push(next);
            }
            let text = match self.text_of(all).await {
                Ok(Some(text)) => text,
                Ok(None) => continue,
                Err(error) => {
                    self.log
                        .error(&format!("could not read what an alert is about: {error}"));
                    continue;
                }
            };
            let problem = self.show(&text).await.err();
            if let Some(problem) = &problem {
                self.log.warn(&format!("an alert was not shown: {problem}"));
            }
            *self.problem.lock().unwrap_or_else(PoisonError::into_inner) = problem;
        }
    }

    async fn text_of(&self, all: Vec<News>) -> Result<Option<AlertText>, HelperError> {
        let read = self.readers.read(move |reader| {
            let mut chats: Vec<ChatNews> = Vec::new();
            for news in all {
                if let Some(known) = chats.iter_mut().find(|known| known.chat.id == news.chat_id) {
                    known.news.push(news);
                    continue;
                }
                // The chat may have been deleted since.
                let Some(resume) = reader.resume_point(&news.chat_id)? else {
                    continue;
                };
                let parent = match &resume.chat.parent_chat_id {
                    Some(id) => reader.resume_point(id)?.map(|parent| parent.chat),
                    None => None,
                };
                chats.push(ChatNews {
                    chat: resume.chat,
                    parent,
                    news: vec![news],
                });
            }
            Ok(chats)
        });
        let chats = read.await?;
        let settings = self.chosen().alerts;
        Ok(alert_text(&chats, &settings, &self.screens.chats()))
    }

    /// Fails with the reason, which holds no text of the alert.
    async fn show(&self, alert: &AlertText) -> Result<(), String> {
        let message = self.links.message(alert).to_string();
        let ended = self.power_shell.run(SHOW_ALERT, &message).await;
        let output = ended.map_err(|error| error.to_string())?;
        let printed = String::from_utf8_lossy(&output.stdout);
        let said: String = printed.trim().chars().take(LONGEST_REASON).collect();
        if !output.status.success() {
            return Err(format!("the script failed with {}. {said}", output.status));
        }
        if !said.is_empty() {
            return Err(format!("Windows has them turned off ({said})"));
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_click_leads_to_the_chat_in_the_window_of_the_daily_copy_or_else_in_a_browser() {
        let alert = |chat_id: Option<&str>| AlertText {
            title: "Shed".to_string(),
            line: "Finished".to_string(),
            chat_id: chat_id.map(str::to_string),
        };
        let interface = || "http://127.0.0.1:4820".to_string();
        let daily = Links::new(Instance::Daily, interface()).message(&alert(Some("a-1")));
        assert_eq!(daily["browser_link"], "http://127.0.0.1:4820/chat/a-1");
        assert_eq!(daily["window_link"], "jdesk://open/chat/a-1");
        let several = Links::new(Instance::Daily, interface()).message(&alert(None));
        assert_eq!(several["window_link"], "jdesk://open/desk");
        let other = Links::new(Instance::Dev, interface()).message(&alert(Some("a-1")));
        assert_eq!(other["window_link"], Value::Null);
    }

    /// WSL and PowerShell each have their own way with a double quote in an argument.
    #[test]
    fn a_script_that_goes_as_an_argument_has_no_double_quote() {
        for script in [
            SHOW_ALERT,
            include_str!("../../../../packaging/windows/keep-awake.ps1"),
        ] {
            assert!(!script.contains('"'));
        }
    }
}
