//! What jdesk asks of Windows. `Windows` shows the alerts of a running helper and keeps the PC awake. `scripts` and
//! `folders` are for the installer and for the backup folder.

mod about;
mod alerts;
mod awake;
mod folders;
mod power_shell;
mod registration;
mod screens;
mod scripts;

use std::sync::{Arc, Mutex, PoisonError};

use jdesk_core::alert::News;
use jdesk_core::settings::Settings;
use tokio::sync::mpsc::{UnboundedReceiver, UnboundedSender, unbounded_channel};

use self::screens::Screens;
use crate::config::Instance;
use crate::log::Log;
use crate::readers::Readers;

pub use self::about::{About, about};
pub use self::alerts::Links;
pub use self::folders::{
    BackupFolder, has_windows_drives, holds_only_backups, is_folder_on_a_drive, is_on_a_drive,
    linux_path, windows_path,
};
pub use self::power_shell::{PowerShell, PowerShellError};
pub use self::screens::OnScreen;
pub use self::scripts::{Scripts, TASK_NAME, is_plain_name, start_error};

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
    /// Whether Windows knows jdesk as an app with alerts. `None` for an instance that leaves the registration alone.
    is_registered: tokio::sync::Mutex<Option<bool>>,
}

impl Windows {
    /// The news goes to `show_alerts`.
    pub fn new(
        readers: Arc<Readers>,
        log: Arc<Log>,
        power_shell: PowerShell,
        links: Links,
        instance: Instance,
        chosen: Settings,
    ) -> (Windows, UnboundedReceiver<News>) {
        let (news, received) = unbounded_channel();
        // The daily copy and the development copy would share it.
        let is_registered = (instance != Instance::Dev).then_some(chosen.alerts.has_any());
        let windows = Windows {
            readers,
            log,
            power_shell,
            links,
            chosen: Mutex::new(chosen),
            screens: Arc::default(),
            news,
            problem: Mutex::new(None),
            is_registered: tokio::sync::Mutex::new(is_registered),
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
}
