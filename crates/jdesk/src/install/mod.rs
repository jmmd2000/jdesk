//! `jdesk install`: puts the daily copy in place. It changes Windows only for a backup folder there, and for what an
//! older install or the user has turned on.
//!
//! Each change is written to the record before it is made, so an install that stops half way can be undone.

pub mod background;
mod changes;
pub mod files;
mod linger;
mod old_agents;
mod places;
mod record;
mod uninstall;
mod wsl_config;

use std::fs;
use std::path::{Path, PathBuf};
use std::time::Duration;

use serde_json::Value;

use self::background::{Background, Switch, check_distribution, wait_until};
pub use self::places::Places;
pub use self::record::Record;
use crate::api::PAGE;
use crate::command;
use crate::config::{BACKUP_VARIABLE, ConfigError};
use crate::control::{self, Request};
use crate::environment_file;
use crate::error::HelperError;
use crate::hold::{self, SERVICE};
use crate::status::Status;
use crate::windows::{BackupFolder, Scripts};

use self::uninstall::restore_wsl_config;
pub use self::uninstall::uninstall;

/// The user's systemd starts a moment after linger is turned on.
const SYSTEMD_LIMIT: Duration = Duration::from_secs(10);
const UNIT: &str = include_str!("../../../../packaging/systemd/jdesk.service");

/// The folders that go with the program.
pub struct Built {
    pub interface: PathBuf,
    pub adapters: PathBuf,
}

/// Installs the program that is running now with what was built for it. `backup` is a folder on a Windows drive, and
/// `start_limit` is how long the helper may take to answer.
pub fn install(
    backup: Option<&str>,
    built: &Built,
    start_limit: Duration,
) -> Result<(), HelperError> {
    let places = Places::read(|name| std::env::var(name).ok())?;
    let distribution = std::env::var("WSL_DISTRO_NAME")
        .map_err(|_| HelperError::Config(ConfigError::Missing("WSL_DISTRO_NAME")))?;
    let earlier = Record::load(&places.record)?;
    let in_background = earlier.as_ref().is_some_and(|record| record.in_background);
    if in_background {
        check_distribution(distribution.clone())?;
    }
    let backup = backup.map(BackupFolder::check).transpose()?;
    if !built.interface.join(PAGE).exists() {
        return Err(HelperError::NoInterface(built.interface.clone()));
    }
    if !built.adapters.join("node_modules").exists() {
        return Err(HelperError::NoAdapters(built.adapters.clone()));
    }
    refuse_while_chats_work(&places.data)?;
    println!(
        "{}",
        changes::list(&places, earlier.as_ref(), backup.as_ref())
    );
    // A program that did not start may have changed the database, so the copy from before it has to stay.
    let has_failed = earlier
        .as_ref()
        .is_some_and(|record| !record.last_start_worked);
    if !has_failed && let Some(copy) = jdesk_store::copy_before_update(&places.data)? {
        println!("Copied the database to {}", copy.display());
    }
    let mut record = earlier.unwrap_or_default();
    record.distribution = Some(distribution.clone());
    // It also starts the user's systemd when WSL has not.
    if let Err(error) = linger::turn_on(&places, &mut record) {
        println!("Warning: linger is off, so jdesk may not start after a restart of WSL: {error}");
    }
    if !wait_until(SYSTEMD_LIMIT, || hold::need_user_systemd().is_ok()) {
        return Err(HelperError::NoUserSystemd);
    }

    place_program(built, &places, &mut record)?;
    files::write(&places.unit, UNIT)?;
    command::run("systemctl", &["--user", "daemon-reload"])?;
    println!("Placed {}", places.program.display());

    let scripts = Scripts::write_to(places.support.join("windows"))?;
    // A line of an earlier install would keep the settings from changing the folder.
    let old_settings = files::read_if_present(&places.settings)?;
    if let Some(backup) = &backup {
        backup.create(&scripts)?;
        remove_backup_setting(&places)?;
        if backup.shares_a_disk_with(&distribution, &scripts) {
            println!(
                "Warning: the backup folder is on the same physical disk as WSL, so one disk failure would take both. To move it, install again with a folder on another disk"
            );
        }
    }
    if let Some(edit) = record.wsl_config.take() {
        restore_wsl_config(&edit)?;
        record.save(&places.record)?;
    }
    if in_background {
        let switch = Switch {
            places: &places,
            scripts: &scripts,
        };
        report(&switch.turn_on(&mut record)?);
    }

    hold::write_lasting_variables()?;
    // This also starts a helper that doesn't run. A start and then a restart would stop it while it is still setting up.
    command::run("systemctl", &["--user", "restart", SERVICE])?;
    if !answers_within(&places.data, start_limit) {
        // The previous program may know no other way to the folder.
        if let Some(text) = old_settings {
            files::write(&places.settings, &text)?;
        }
        return Err(HelperError::DidNotStart {
            seconds: start_limit.as_secs(),
            way_back: way_back(&places),
        });
    }
    record.last_start_worked = true;
    old_agents::remove(&places)?;
    if let Some(backup) = backup {
        record.backup_set = false;
        let folder = backup.linux.display().to_string();
        control::ask::<()>(&places.data, &Request::SetBackupFolder(folder.clone()))?;
        println!("Backups go to {folder}, which only your Windows account can open");
    }
    record.save(&places.record)?;
    let program = places.program.display();
    println!("The helper is running. To see how it is: JDESK_INSTANCE=daily {program} status");
    println!(
        "To open jdesk in a browser, use the address that this prints: JDESK_INSTANCE=daily {program} open"
    );
    Ok(())
}

/// Says what came of turning the background on.
pub fn report(background: &Background) {
    match background {
        Background::On => println!("jdesk keeps running in the background"),
        Background::Off => println!("jdesk doesn't run in the background"),
        Background::Failing(error) => {
            println!("Warning: jdesk doesn't keep running in the background yet: {error}");
            println!(r"The log of the Windows task is %LOCALAPPDATA%\jdesk\start-wsl.log");
        }
    }
}

/// Fails for the reasons that can pass by themselves, before anything is fetched or changed.
pub fn may_install() -> Result<(), HelperError> {
    let places = Places::read(|name| std::env::var(name).ok())?;
    refuse_while_chats_work(&places.data)
}

/// The restart at the end ends every agent. A helper that gives no answer has no chats to lose. The one that runs can be of
/// another version, so nothing else of its answer has to be understood.
fn refuse_while_chats_work(data: &Path) -> Result<(), HelperError> {
    let status: Value = control::ask(data, &Request::Status).unwrap_or_default();
    let chats = status["chats"].as_array().into_iter().flatten();
    let working = chats.filter(|chat| chat["is_working"] == true).count();
    if working > 0 {
        return Err(HelperError::ChatsWorking(working));
    }
    Ok(())
}

/// A folder that goes with the program, and where the one it replaces is kept.
struct FolderPlace<'a> {
    from: &'a Path,
    to: &'a Path,
    previous: &'a Path,
}

/// Puts the new program and its folders in, and keeps the old ones beside them if they worked. A running helper keeps its old program
/// until it restarts. They go together, because the interface and the adapters are those the program was built with.
fn place_program(built: &Built, places: &Places, record: &mut Record) -> Result<(), HelperError> {
    let source = std::env::current_exe().map_err(HelperError::Runtime)?;
    let new_program = places.program.with_extension("new");
    files::make_folder_of(&new_program)?;
    fs::copy(&source, &new_program).map_err(HelperError::io("copy to", &new_program))?;
    let folders = [
        FolderPlace {
            from: &built.interface,
            to: &places.interface,
            previous: &places.previous_interface,
        },
        FolderPlace {
            from: &built.adapters,
            to: &places.adapters,
            previous: &places.previous_adapters,
        },
    ];
    for folder in &folders {
        let new = folder.to.with_extension("new");
        files::remove_folder_if_present(&new)?;
        files::copy_folder(folder.from, &new)?;
    }

    // The way back leads only to a program that has worked. After a failed start, the ones in place are dropped,
    // and any previous ones stay.
    let old_ones_worked = record.last_start_worked;
    record.last_start_worked = false;
    record.save(&places.record)?;
    if old_ones_worked {
        files::rename_if_present(&places.program, &places.previous_program)?;
        for folder in &folders {
            files::remove_folder_if_present(folder.previous)?;
            files::rename_if_present(folder.to, folder.previous)?;
        }
    }
    fs::rename(&new_program, &places.program).map_err(HelperError::io("rename", &new_program))?;
    for folder in &folders {
        let new = folder.to.with_extension("new");
        files::remove_folder_if_present(folder.to)?;
        fs::rename(&new, folder.to).map_err(HelperError::io("rename", &new))?;
    }
    Ok(())
}

fn user_name() -> Result<String, HelperError> {
    std::env::var("USER").map_err(|_| HelperError::Config(ConfigError::Missing("USER")))
}

/// Takes the folder of an earlier install out of the service's settings.
fn remove_backup_setting(places: &Places) -> Result<(), HelperError> {
    let settings = files::read_if_present(&places.settings)?.unwrap_or_default();
    let settings = environment_file::with_setting(&settings, BACKUP_VARIABLE, None);
    if settings.is_empty() {
        return files::remove_if_present(&places.settings);
    }
    files::write(&places.settings, &settings)
}

fn answers_within(data: &Path, limit: Duration) -> bool {
    wait_until(limit, || {
        control::ask::<Status>(data, &Request::Status).is_ok()
    })
}

/// What to run after a failed start.
fn way_back(places: &Places) -> String {
    if !places.previous_program.exists() {
        return format!(
            "There is no previous program to go back to. To remove this one: '{}' uninstall",
            places.program.display()
        );
    }
    let mut steps = vec![format!(
        "mv '{}' '{}'",
        places.previous_program.display(),
        places.program.display()
    )];
    for (folder, previous) in [
        (&places.interface, &places.previous_interface),
        (&places.adapters, &places.previous_adapters),
    ] {
        if previous.exists() {
            let folder = folder.display();
            steps.push(format!("rm -r '{folder}'"));
            steps.push(format!("mv '{}' '{folder}'", previous.display()));
        }
    }
    steps.push(format!("systemctl --user restart {SERVICE}"));
    format!(
        "To go back to the previous program:\n  {}",
        steps.join(" && ")
    )
}
