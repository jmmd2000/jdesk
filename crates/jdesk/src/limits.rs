//! When a chat sleeps and how many may be awake: an environment variable when it is set, and the user's choice
//! otherwise.

use std::time::Duration;

use jdesk_core::api::Limit;
use jdesk_core::settings::{Settings, USUAL_IDLE_MINUTES, USUAL_LIVE_LIMIT};

use crate::config::{IDLE_VARIABLE, LIVE_LIMIT_VARIABLE};

/// What the environment sets.
#[derive(Debug, Clone, Copy)]
pub struct FixedLimits {
    pub idle: Option<Duration>,
    pub live_limit: Option<usize>,
}

impl FixedLimits {
    pub fn idle(&self, settings: &Settings) -> Duration {
        let minutes = settings.idle_minutes.unwrap_or(USUAL_IDLE_MINUTES);
        self.idle
            .unwrap_or(Duration::from_secs(u64::from(minutes) * 60))
    }

    pub fn live_limit(&self, settings: &Settings) -> usize {
        let chosen = settings.live_limit.unwrap_or(USUAL_LIVE_LIMIT);
        self.live_limit.unwrap_or(chosen as usize)
    }

    pub fn idle_shown(&self, settings: &Settings) -> Limit {
        Limit {
            value: self.idle(settings).as_secs_f64() / 60.0,
            variable: self.idle.map(|_| IDLE_VARIABLE),
        }
    }

    pub fn live_limit_shown(&self, settings: &Settings) -> Limit {
        Limit {
            value: self.live_limit(settings) as f64,
            variable: self.live_limit.map(|_| LIVE_LIMIT_VARIABLE),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_variable_wins_over_the_users_choice_and_the_choice_over_the_usual_value() {
        let chosen = Settings {
            idle_minutes: Some(45),
            live_limit: Some(6),
            ..Settings::default()
        };
        let none_fixed = FixedLimits {
            idle: None,
            live_limit: None,
        };
        let fixed = FixedLimits {
            idle: Some(Duration::from_secs(30)),
            live_limit: Some(2),
        };
        let both = |limits: FixedLimits, settings: &Settings| {
            (limits.idle(settings).as_secs(), limits.live_limit(settings))
        };
        assert_eq!(both(none_fixed, &Settings::default()), (20 * 60, 3));
        assert_eq!(both(none_fixed, &chosen), (45 * 60, 6));
        assert_eq!(both(fixed, &chosen), (30, 2));
        assert_eq!(none_fixed.idle_shown(&chosen).variable, None);
        let shown = fixed.idle_shown(&chosen);
        assert_eq!((shown.value, shown.variable), (0.5, Some(IDLE_VARIABLE)));
    }
}
