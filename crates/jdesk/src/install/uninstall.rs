//! `jdesk uninstall`: reverses what the record says the installer did.

use std::fs;

use super::places::Places;
use super::record::{Record, WslConfigEdit};
use super::windows::Scripts;
use super::{BACKUP_SETTING, files, user_name, wsl_config};
use crate::command;
use crate::environment_file;
use crate::error::HelperError;
use crate::hold::SERVICE;

/// Removes the service, the programs and the Windows changes. The data and the backups stay.
/// The record goes last, so an uninstall that stops half way can be run again.
pub fn uninstall() -> Result<(), HelperError> {
    let places = Places::read(|name| std::env::var(name).ok())?;
    let mut record = Record::load(&places.record)?.ok_or(HelperError::NotInstalled)?;

    // The task goes first, because it would start the service again.
    let scripts = Scripts::write_to(places.support.join("windows"))?;
    scripts.remove_start_task()?;
    // `jdesk hold` ends when this file is gone.
    files::remove_if_present(&places.session_file)?;
    // They share a folder with the task's files, which goes with the last of them.
    scripts.remove_alerts()?;
    scripts.remove_task_files()?;

    if places.unit.exists() {
        command::run("systemctl", &["--user", "stop", SERVICE])?;
        files::remove_if_present(&places.unit)?;
        command::run("systemctl", &["--user", "daemon-reload"])?;
    }
    println!("Removed the Windows task and the service");

    if let Some(edit) = record.wsl_config.take() {
        restore_wsl_config(&edit)?;
        record.save(&places.record)?;
    }
    if record.backup_set {
        remove_backup_setting(&places)?;
    }
    if record.linger_turned_on {
        let user = user_name()?;
        command::run("loginctl", &["disable-linger", &user])?;
        println!("Turned linger off for {user}");
    }

    files::remove_if_present(&places.program)?;
    files::remove_if_present(&places.previous_program)?;
    fs::remove_dir_all(&places.support).map_err(HelperError::io("delete", &places.support))?;

    println!("Removed the programs");
    println!(
        "Left alone: the data in {}, and the backup folder if you set one",
        places.data.display()
    );
    println!(
        "If you installed the jdesk window, remove it in Windows, under Settings, Apps, Installed apps"
    );
    Ok(())
}

fn restore_wsl_config(edit: &WslConfigEdit) -> Result<(), HelperError> {
    let text = files::read_if_present(&edit.file)?.unwrap_or_default();
    let Some(restored) = wsl_config::undo(&text, &edit.change) else {
        println!(
            "Left {} alone, because the lines jdesk added have changed since",
            edit.file.display()
        );
        return Ok(());
    };

    let Some(copy) = &edit.copy else {
        // The install made the file, so it goes unless something else is in it now.
        if restored.is_empty() {
            return files::remove_if_present(&edit.file);
        }
        return files::replace(&edit.file, &restored);
    };
    files::replace(&edit.file, &restored)?;
    println!("Restored {}", edit.file.display());
    if files::read_if_present(copy)?.is_some_and(|original| original == restored) {
        return files::remove_if_present(copy);
    }
    println!(
        "It has other changes since the install, so the copy from before stays at {}",
        copy.display()
    );
    Ok(())
}

fn remove_backup_setting(places: &Places) -> Result<(), HelperError> {
    let settings = files::read_if_present(&places.settings)?.unwrap_or_default();
    let settings = environment_file::with_setting(&settings, BACKUP_SETTING, None);
    if settings.is_empty() {
        return files::remove_if_present(&places.settings);
    }
    files::write(&places.settings, &settings)
}
