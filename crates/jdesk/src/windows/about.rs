//! Asks Windows for what a report says of it.

use serde::Deserialize;

use super::Windows;
use super::power_shell::PowerShell;

const READ_ABOUT: &str = include_str!("../../../../packaging/windows/read-about.ps1");

/// The Windows side of a report. A text is empty when there is nothing to say.
#[derive(Debug, Default, Deserialize)]
pub struct About {
    pub windows: String,
    /// The first line that WSL prints of its version, in the language of Windows.
    pub wsl: String,
    /// The version of jdesk's window.
    pub window: String,
    /// The free space of the drive that holds WSL's disk file. `None` when Windows can't tell.
    pub disk_free_bytes: Option<u64>,
    pub window_log: String,
    pub start_log: String,
}

impl Windows {
    /// Fails with the reason that Windows did not tell.
    pub async fn about(&self) -> Result<About, String> {
        about(&self.power_shell).await
    }
}

pub async fn about(power_shell: &PowerShell) -> Result<About, String> {
    let ran = power_shell
        .run(READ_ABOUT, &power_shell.distribution())
        .await;
    let output = ran.map_err(|error| error.to_string())?;
    if !output.status.success() {
        return Err(format!("the script failed with {}", output.status));
    }
    serde_json::from_slice(&output.stdout).map_err(|_| "the script's answer is no JSON".to_string())
}
