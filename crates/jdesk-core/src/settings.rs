//! What the user has chosen for every window: how a new chat starts, when a chat sleeps, and which alerts come.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::record::Agent;

/// How long a chat does nothing before it sleeps, with no choice of the user's.
pub const USUAL_IDLE_MINUTES: u32 = 20;
/// How many chats may be awake, with no choice of the user's.
pub const USUAL_LIVE_LIMIT: u32 = 3;
const MOST_IDLE_MINUTES: u32 = 7 * 24 * 60;
const HIGHEST_LIVE_LIMIT: u32 = 20;

/// A field that is null has not been chosen.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(default)]
pub struct Settings {
    pub new_chat: NewChatSettings,
    /// How many minutes a chat does nothing before it sleeps.
    pub idle_minutes: Option<u32>,
    /// How many chats may be awake at once.
    pub live_limit: Option<u32>,
    /// Whether the PC stays awake while a chat works.
    pub keep_awake: bool,
    pub alerts: AlertSettings,
}

impl Default for Settings {
    fn default() -> Settings {
        Settings {
            new_chat: NewChatSettings::default(),
            idle_minutes: None,
            live_limit: None,
            keep_awake: true,
            alerts: AlertSettings::default(),
        }
    }
}

/// Which news of a chat becomes a Windows alert.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(default)]
pub struct AlertSettings {
    pub needs_answer: bool,
    pub finished: bool,
    /// Also for a turn that has stalled.
    pub failed: bool,
}

impl AlertSettings {
    pub fn has_any(self) -> bool {
        self.needs_answer || self.finished || self.failed
    }
}

impl Default for AlertSettings {
    fn default() -> AlertSettings {
        AlertSettings {
            needs_answer: true,
            finished: true,
            failed: true,
        }
    }
}

/// What a new chat starts with. A client puts it in `chat.start`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(default)]
pub struct NewChatSettings {
    /// The model with the agent that runs it. Null for those of the last chat.
    pub model: Option<ChosenModel>,
    /// A level of that model. Null for that of the agent's last chat.
    pub effort: Option<String>,
    pub mode: SharedMode,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct ChosenModel {
    pub agent: Agent,
    /// Null for the agent's own default.
    pub model: Option<String>,
}

/// What an agent may do without asking, under one name for every agent.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum SharedMode {
    #[default]
    Ask,
    Edits,
    Auto,
    Full,
    Plan,
}

#[derive(Debug, PartialEq, Eq, thiserror::Error)]
pub enum SettingsError {
    #[error("a chat can be idle for 1 to {MOST_IDLE_MINUTES} minutes")]
    IdleMinutes,
    #[error("from 1 to {HIGHEST_LIVE_LIMIT} chats can be awake")]
    LiveLimit,
}

impl Settings {
    pub fn check(&self) -> Result<(), SettingsError> {
        let is_in =
            |value: Option<u32>, most: u32| value.is_none_or(|value| (1..=most).contains(&value));
        if !is_in(self.idle_minutes, MOST_IDLE_MINUTES) {
            return Err(SettingsError::IdleMinutes);
        }
        if !is_in(self.live_limit, HIGHEST_LIVE_LIMIT) {
            return Err(SettingsError::LiveLimit);
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_that_name_no_switch_have_every_switch_on() {
        let settings: Settings = serde_json::from_str(r#"{ "idle_minutes": 45 }"#).unwrap();
        assert!(settings.keep_awake);
        assert_eq!(settings.alerts, AlertSettings::default());
        assert!(settings.alerts.finished);
    }
}
