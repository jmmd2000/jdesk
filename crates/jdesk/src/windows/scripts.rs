//! Runs the scripts that change the Windows side, for the installer and for the choice of a backup folder.

use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};

use super::folders::{linux_path, windows_path};
use crate::command;
use crate::error::HelperError;
use crate::install::files;

/// The task's name in Task Scheduler.
pub const TASK_NAME: &str = "jdesk helper";

const REGISTER_START_TASK: &str = "register-start-task.ps1";
const REMOVE_START_TASK: &str = "remove-start-task.ps1";
/// The app that the alerts come from. `show-alert.ps1` has the same ID.
const ALERTS_APP_ID: &str = "dev.jdesk.helper";

const REGISTER_ALERTS: &str = "register-alerts.ps1";
const REMOVE_ALERTS: &str = "remove-alerts.ps1";
const REMOVE_TASK_FILES: &str = "remove-task-files.ps1";
const CREATE_BACKUP_FOLDER: &str = "create-backup-folder.ps1";
pub(super) const COMPARE_DISKS: &str = "compare-disks.ps1";

/// Every script, built into the program so the uninstaller works without the repo.
const SCRIPTS: [(&str, &str); 8] = [
    (
        "start-wsl.js",
        include_str!("../../../../packaging/windows/start-wsl.js"),
    ),
    (
        REGISTER_START_TASK,
        include_str!("../../../../packaging/windows/register-start-task.ps1"),
    ),
    (
        REMOVE_START_TASK,
        include_str!("../../../../packaging/windows/remove-start-task.ps1"),
    ),
    (
        REGISTER_ALERTS,
        include_str!("../../../../packaging/windows/register-alerts.ps1"),
    ),
    (
        REMOVE_ALERTS,
        include_str!("../../../../packaging/windows/remove-alerts.ps1"),
    ),
    (
        REMOVE_TASK_FILES,
        include_str!("../../../../packaging/windows/remove-task-files.ps1"),
    ),
    (
        CREATE_BACKUP_FOLDER,
        include_str!("../../../../packaging/windows/create-backup-folder.ps1"),
    ),
    (
        COMPARE_DISKS,
        include_str!("../../../../packaging/windows/compare-disks.ps1"),
    ),
];

const ALERT_ICON: &[u8] = include_bytes!("../../../../ui/static/icon-192.png");

/// The scripts, written to a folder that Windows can read.
pub struct Scripts {
    folder: PathBuf,
    /// What the scripts are started with. `None` for this program's own.
    environment: Option<HashMap<String, String>>,
}

impl Scripts {
    pub fn write_to(folder: PathBuf) -> Result<Scripts, HelperError> {
        for (name, text) in SCRIPTS {
            files::write(&folder.join(name), text)?;
        }
        let icon = folder.join("alert-icon.png");
        fs::write(&icon, ALERT_ICON).map_err(HelperError::io("write", &icon))?;
        Ok(Scripts {
            folder,
            environment: None,
        })
    }

    /// Only a program that knows of an open WSL session can start a Windows one, and the helper itself may not.
    pub fn with_environment(self, environment: HashMap<String, String>) -> Scripts {
        Scripts {
            environment: Some(environment),
            ..self
        }
    }

    /// Registers the task that starts WSL and the helper at sign-in, and starts it now.
    pub fn register_start_task(
        &self,
        distribution: &str,
        program: &Path,
    ) -> Result<(), HelperError> {
        let program = program.display().to_string();
        self.run(
            REGISTER_START_TASK,
            &[
                "-TaskName",
                TASK_NAME,
                "-Distribution",
                distribution,
                "-Program",
                &program,
            ],
        )?;
        Ok(())
    }

    pub fn remove_start_task(&self) -> Result<(), HelperError> {
        self.run(REMOVE_START_TASK, &["-TaskName", TASK_NAME])?;
        Ok(())
    }

    /// Gives the alerts the name and the icon of jdesk.
    pub fn register_alerts(&self) -> Result<(), HelperError> {
        self.run(REGISTER_ALERTS, &["-AppID", ALERTS_APP_ID])?;
        Ok(())
    }

    pub fn remove_alerts(&self) -> Result<(), HelperError> {
        self.run(REMOVE_ALERTS, &["-AppID", ALERTS_APP_ID])?;
        Ok(())
    }

    /// Deletes the task's script and log. The log is in use until `jdesk hold` has ended.
    pub fn remove_task_files(&self) -> Result<(), HelperError> {
        self.run(REMOVE_TASK_FILES, &[])?;
        Ok(())
    }

    /// Makes the folder if need be, and lets only the current Windows account open it.
    pub fn create_backup_folder(&self, folder: &str) -> Result<(), HelperError> {
        self.run(CREATE_BACKUP_FOLDER, &["-Folder", folder])?;
        Ok(())
    }

    /// Runs a script and returns what it prints.
    pub(super) fn run(&self, script: &str, arguments: &[&str]) -> Result<String, HelperError> {
        let path = windows_path(&self.folder.join(script))?;
        let mut all = vec![
            "-NoProfile",
            "-NonInteractive",
            "-ExecutionPolicy",
            "Bypass",
            "-File",
            &path,
        ];
        all.extend(arguments);
        command::run_with("powershell.exe", &all, self.environment.as_ref())
    }
}

/// The Windows user's `.wslconfig`, as a path WSL can open.
pub fn wsl_config_file() -> Result<PathBuf, HelperError> {
    Ok(user_folder("UserProfile")?.join(".wslconfig"))
}

/// The log of the start task, as a path WSL can open.
pub fn start_log_file() -> Result<PathBuf, HelperError> {
    Ok(user_folder("LocalApplicationData")?.join("jdesk/start-wsl.log"))
}

/// A folder of the Windows user, by the name that .NET has for it.
fn user_folder(name: &str) -> Result<PathBuf, HelperError> {
    let script = format!(
        "[Console]::OutputEncoding = [Text.Encoding]::UTF8; [Environment]::GetFolderPath('{name}')"
    );
    let folder = command::run(
        "powershell.exe",
        &["-NoProfile", "-NonInteractive", "-Command", &script],
    )?;
    linux_path(&folder)
}

/// Whether the start task can name the distro to wsl.exe, which takes no quotes around the name.
pub fn is_plain_name(distribution: &str) -> bool {
    let is_plain = |letter: char| letter.is_ascii_alphanumeric() || "._-".contains(letter);
    !distribution.is_empty() && distribution.chars().all(is_plain)
}

/// What the last try that has ended printed, from the text of the start task's log. `None` when it printed nothing.
pub fn start_error(log: &str) -> Option<String> {
    let mut printed = Vec::new();
    let mut last = None;
    for line in log.lines().map(str::trim) {
        match own_message(line) {
            Some(message) if message.starts_with("starting ") => printed.clear(),
            Some(_) => last = Some(printed.join(" ")),
            None => printed.push(line),
        }
    }
    last.filter(|text| !text.trim().is_empty())
}

/// The message of a line that `start-wsl.js` wrote itself, which starts with a time such as `2027-01-31 09:30:00`.
fn own_message(line: &str) -> Option<&str> {
    let (time, message) = line.split_at_checked(20)?;
    let is_time = time.bytes().enumerate().all(|(place, byte)| match place {
        4 | 7 => byte == b'-',
        10 | 19 => byte == b' ',
        13 | 16 => byte == b':',
        _ => byte.is_ascii_digit(),
    });
    is_time.then_some(message)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_name_that_needs_no_quotes_is_plain() {
        assert!(is_plain_name("Ubuntu-24.04"));
        for name in ["", "Some Distro", "a\"b", "a&b", "%PATH%", "é"] {
            assert!(!is_plain_name(name), "{name} was accepted");
        }
    }

    #[test]
    fn the_error_of_the_start_task_is_that_of_the_last_try_that_ended() {
        let first = "2027-01-31 09:30:00 starting Ubuntu\r\nAn older error.\r\n2027-01-31 09:30:01 Ubuntu stopped with exit code 1. Starting it again in 10 seconds\r\n";
        let second = "2027-01-31 09:30:11 starting Ubuntu\r\nThere is no such distribution.\r\nError code: ABC\r\n2027-01-31 09:30:12 Ubuntu stopped with exit code -1. Starting it again in 10 seconds\r\n";
        let running = "2027-01-31 09:30:22 starting Ubuntu\r\n";
        let expected = Some("There is no such distribution. Error code: ABC".to_string());
        assert_eq!(start_error(&format!("{first}{second}")), expected);
        assert_eq!(start_error(&format!("{first}{second}{running}")), expected);
        assert_eq!(start_error(running), None);
        assert_eq!(start_error(""), None);
    }

    #[test]
    fn the_alerts_use_the_app_that_the_install_registers() {
        let script = include_str!("../../../../packaging/windows/show-alert.ps1");
        assert!(script.contains(&format!("'{ALERTS_APP_ID}'")));
    }
}
