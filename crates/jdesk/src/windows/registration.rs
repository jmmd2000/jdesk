//! Tells Windows about jdesk while any alert is on, so that an alert carries its name and icon.

use std::sync::{Arc, PoisonError};

use base64::Engine;
use base64::prelude::BASE64_STANDARD;

use super::Windows;

const REGISTER: &str = include_str!("../../../../packaging/windows/register-alerts.ps1");
const REMOVE: &str = include_str!("../../../../packaging/windows/remove-alerts.ps1");
const ICON: &[u8] = include_bytes!("../../../../ui/static/icon-192.png");

impl Windows {
    /// Registers jdesk when an alert is on, and takes it away when the last one is turned off. A helper calls it at its
    /// start too, because the data can be older than what Windows has. Two calls at the
    /// same time go one after the other, and the second sees what counts by then.
    pub async fn match_registration(self: Arc<Self>) {
        let mut registered = self.is_registered.lock().await;
        let Some(is_registered) = *registered else {
            return;
        };
        let is_wanted = self.chosen().alerts.has_any();
        if is_wanted == is_registered {
            return;
        }
        let ran = if is_wanted {
            self.power_shell
                .run(REGISTER, &BASE64_STANDARD.encode(ICON))
                .await
        } else {
            self.power_shell.run(REMOVE, "").await
        };
        let problem = match ran {
            Ok(output) if output.status.success() => {
                *registered = Some(is_wanted);
                None
            }
            Ok(output) => Some(format!("the script failed with {}", output.status)),
            Err(error) => Some(error.to_string()),
        };
        if let Some(problem) = &problem {
            self.log
                .warn(&format!("Windows was not told about the alerts: {problem}"));
        }
        *self.problem.lock().unwrap_or_else(PoisonError::into_inner) = problem;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_alert_uses_the_app_that_is_registered() {
        let show = include_str!("../../../../packaging/windows/show-alert.ps1");
        assert!(show.contains("'dev.jdesk.helper'"));
        for script in [REGISTER, REMOVE] {
            assert!(script.contains(r"AppUserModelId\dev.jdesk.helper'"));
        }
    }
}
