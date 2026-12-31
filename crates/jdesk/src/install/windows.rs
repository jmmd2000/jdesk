//! Runs the scripts that change the Windows side.

use std::fs;
use std::path::{Path, PathBuf};

use jdesk_store::{is_backup_content, is_daily_copy};

use super::files;
use crate::command;
use crate::error::HelperError;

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
const COMPARE_DISKS: &str = "compare-disks.ps1";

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
}

impl Scripts {
    pub fn write_to(folder: PathBuf) -> Result<Scripts, HelperError> {
        for (name, text) in SCRIPTS {
            files::write(&folder.join(name), text)?;
        }
        let icon = folder.join("alert-icon.png");
        fs::write(&icon, ALERT_ICON).map_err(HelperError::io("write", &icon))?;
        Ok(Scripts { folder })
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

    fn create_backup_folder(&self, folder: &str) -> Result<(), HelperError> {
        self.run(CREATE_BACKUP_FOLDER, &["-Folder", folder])?;
        Ok(())
    }

    /// Runs a script and returns what it prints.
    fn run(&self, script: &str, arguments: &[&str]) -> Result<String, HelperError> {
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
        command::run("powershell.exe", &all)
    }
}

/// The Windows user's `.wslconfig`, as a path WSL can open.
pub fn wsl_config_file() -> Result<PathBuf, HelperError> {
    let script = "[Console]::OutputEncoding = [Text.Encoding]::UTF8; [Environment]::GetFolderPath('UserProfile')";
    let home = command::run(
        "powershell.exe",
        &["-NoProfile", "-NonInteractive", "-Command", script],
    )?;
    Ok(linux_path(&home)?.join(".wslconfig"))
}

/// A backup folder on a Windows drive that has passed the checks.
pub struct BackupFolder {
    windows: String,
    pub linux: PathBuf,
}

impl BackupFolder {
    /// Checks the path, and changes nothing. A folder that holds anything but daily copies is refused,
    /// because the installer closes the folder to every other account.
    pub fn check(path: &str) -> Result<BackupFolder, HelperError> {
        let refused = |reason: &str| HelperError::BackupFolder {
            path: path.to_string(),
            reason: reason.to_string(),
        };
        let windows = path.trim_end_matches('\\');
        if !is_folder_on_a_drive(windows) {
            return Err(refused(
                r"it must be a full Windows path to a folder, such as X:\jdesk backup",
            ));
        }
        let linux = linux_path(windows)?;
        if linux.exists() && !holds_only_backups(&linux)? {
            return Err(refused(
                "it holds other files. Name a new folder or an empty one",
            ));
        }
        Ok(BackupFolder {
            windows: windows.to_string(),
            linux,
        })
    }

    pub fn create(&self, scripts: &Scripts) -> Result<(), HelperError> {
        scripts.create_backup_folder(&self.windows)
    }

    /// Whether the folder is on the physical disk that holds the WSL distro. False when Windows can't tell.
    pub fn shares_a_disk_with(&self, distribution: &str, scripts: &Scripts) -> bool {
        let arguments = ["-Distribution", distribution, "-Folder", &self.windows];
        scripts
            .run(COMPARE_DISKS, &arguments)
            .is_ok_and(|answer| answer == "same")
    }
}

/// True for `D:\folder`. False for a whole drive, a relative path, a path with `..` and a path Windows can't use.
fn is_folder_on_a_drive(path: &str) -> bool {
    let mut parts = path.split('\\');
    let drive = parts.next().unwrap_or_default();
    let is_drive = drive.len() == 2
        && drive.starts_with(|letter: char| letter.is_ascii_alphabetic())
        && drive.ends_with(':');
    let folders: Vec<&str> = parts.collect();
    let is_name = |name: &&str| {
        !matches!(*name, "" | "." | "..")
            && !name.contains(|character: char| {
                character.is_control() || "\"/:*?<>|".contains(character)
            })
    };
    is_drive && !folders.is_empty() && folders.iter().all(is_name)
}

fn holds_only_backups(folder: &Path) -> Result<bool, HelperError> {
    for entry in fs::read_dir(folder).map_err(HelperError::io("list", folder))? {
        let path = entry.map_err(HelperError::io("list", folder))?.path();
        let name = path.file_name().and_then(|name| name.to_str());
        let is_copy = path.is_file() && name.is_some_and(is_daily_copy);
        if !is_copy && !is_backup_content(&path) {
            return Ok(false);
        }
    }
    Ok(true)
}

fn windows_path(path: &Path) -> Result<String, HelperError> {
    command::run("wslpath", &["-w", &path.display().to_string()])
}

fn linux_path(path: &str) -> Result<PathBuf, HelperError> {
    command::run("wslpath", &["-u", path]).map(PathBuf::from)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_alerts_use_the_app_that_the_install_registers() {
        let script = include_str!("../../../../packaging/windows/show-alert.ps1");
        assert!(script.contains(&format!("'{ALERTS_APP_ID}'")));
    }

    #[test]
    fn a_backup_folder_must_be_a_folder_on_a_drive() {
        assert!(is_folder_on_a_drive(r"D:\jdesk backup"));
        assert!(is_folder_on_a_drive(r"e:\copies\jdesk"));
        for path in [
            "",
            "D:",
            "jdesk",
            r"\\server\share",
            r"D:jdesk",
            r"D:\..",
            r"D:\a\..\b",
            r"D:\a\\b",
            "D:/jdesk",
            "/mnt/d/jdesk",
            r#"D:\a"b"#,
        ] {
            assert!(!is_folder_on_a_drive(path), "{path} was accepted");
        }
    }
}
