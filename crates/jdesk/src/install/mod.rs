//! `jdesk install`: puts the daily copy in place, on the Linux side and the Windows side.
//!
//! Each change is written to the record before it is made, so an install that stops half way can be undone.

mod changes;
pub mod files;
mod places;
mod record;
mod uninstall;
mod wsl_config;

use std::fs;
use std::path::{Path, PathBuf};
use std::thread;
use std::time::{Duration, Instant};

use self::places::Places;
use self::record::{Record, WslConfigEdit};
use crate::api::PAGE;
use crate::command;
use crate::config::{BACKUP_VARIABLE, ConfigError};
use crate::control::{self, Request};
use crate::environment_file;
use crate::error::HelperError;
use crate::hold::SERVICE;
use crate::status::Status;
use crate::windows::{self, BackupFolder, Scripts};

pub use self::uninstall::uninstall;

const UNIT: &str = include_str!("../../../../packaging/systemd/jdesk.service");
const SESSION_LIMIT: Duration = Duration::from_secs(30);
const LOOK_EVERY: Duration = Duration::from_millis(200);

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
    if !windows::is_plain_name(&distribution) {
        return Err(HelperError::Config(ConfigError::Invalid {
            name: "WSL_DISTRO_NAME",
            value: distribution,
            expected: "a name of letters, digits, `.`, `_` and `-`, for the Windows task to start it",
        }));
    }
    let backup = backup.map(BackupFolder::check).transpose()?;
    if !built.interface.join(PAGE).exists() {
        return Err(HelperError::NoInterface(built.interface.clone()));
    }
    if !built.adapters.join("node_modules").exists() {
        return Err(HelperError::NoAdapters(built.adapters.clone()));
    }
    refuse_while_chats_work(&places.data)?;
    let earlier = Record::load(&places.record)?;
    println!("{}", changes::list(&places, backup.as_ref()));
    // A program that did not start may have changed the database, so the copy from before it has to stay.
    let has_failed = earlier
        .as_ref()
        .is_some_and(|record| !record.last_start_worked);
    if !has_failed && let Some(copy) = jdesk_store::copy_before_update(&places.data)? {
        println!("Copied the database to {}", copy.display());
    }
    let mut record = earlier.unwrap_or_default();

    place_program(built, &places, &mut record)?;
    files::write(&places.unit, UNIT)?;
    command::run("systemctl", &["--user", "daemon-reload"])?;
    println!("Placed {}", places.program.display());
    turn_linger_on(&places, &mut record)?;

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
    turn_idle_shutdown_off(&places, &mut record)?;
    start_windows_task(&scripts, &distribution, &places)?;
    scripts.register_alerts()?;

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

/// The restart at the end ends every agent. A helper that gives no answer has no chats to lose.
fn refuse_while_chats_work(data: &Path) -> Result<(), HelperError> {
    let working =
        control::ask::<Status>(data, &Request::Status).map_or(0, |status| status.working_chats());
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

/// Linger lets the user's services run when no terminal is open.
fn turn_linger_on(places: &Places, record: &mut Record) -> Result<(), HelperError> {
    let user = user_name()?;
    // It fails for a user who is not logged in, as is usual in WSL, unless linger is on.
    let linger = command::run(
        "loginctl",
        &["show-user", &user, "--property=Linger", "--value"],
    );
    if linger.is_ok_and(|linger| linger == "yes") {
        return Ok(());
    }
    record.linger_turned_on = true;
    record.save(&places.record)?;
    command::run("loginctl", &["enable-linger", &user])?;
    println!("Turned linger on for {user}");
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

fn turn_idle_shutdown_off(places: &Places, record: &mut Record) -> Result<(), HelperError> {
    let file = windows::wsl_config_file()?;
    let original = files::read_if_present(&file)?;
    let text = original.as_deref().unwrap_or_default();
    let Some((edited, change)) = wsl_config::turn_idle_shutdown_off(text) else {
        return Ok(());
    };

    // After an earlier edit, the kept copy has the only text from before jdesk.
    let kept = record
        .wsl_config
        .take()
        .and_then(|edit| edit.copy)
        .filter(|copy| copy.exists());
    let copy = match original {
        _ if kept.is_some() => kept,
        Some(_) => {
            let copy = file.with_file_name(".wslconfig.before-jdesk");
            fs::copy(&file, &copy).map_err(HelperError::io("copy to", &copy))?;
            Some(copy)
        }
        None => None,
    };
    record.wsl_config = Some(WslConfigEdit {
        file: file.clone(),
        copy,
        change,
    });
    record.save(&places.record)?;
    files::replace(&file, &edited)?;
    println!(
        "Turned WSL's idle shutdown off in {}. It takes effect when WSL next starts",
        file.display()
    );
    Ok(())
}

/// Registers and starts the Windows task, then waits for its session to write the file the service reads.
fn start_windows_task(
    scripts: &Scripts,
    distribution: &str,
    places: &Places,
) -> Result<(), HelperError> {
    // A file from an earlier session would look like the new one.
    files::remove_if_present(&places.session_file)?;
    let log = windows::start_log_file()?;
    let old_length = read_log(&log).len();
    scripts.register_start_task(distribution, &places.program)?;
    println!("Registered the Windows task \"{}\"", windows::TASK_NAME);

    if !wait_until(SESSION_LIMIT, || places.session_file.exists()) {
        println!(
            "Warning: the Windows task has not opened its WSL session yet. Until it does, agents can't start Windows programs, and WSL may stop when the last terminal closes. The helper needs no restart once it has."
        );
        let text = read_log(&log);
        // A log that has grown too large is started again.
        let new_text = text.get(old_length..).unwrap_or(&text);
        if let Some(error) = windows::start_error(new_text) {
            println!("The task's last error: {error}");
        }
        println!(r"Its log is %LOCALAPPDATA%\jdesk\start-wsl.log");
    }
    Ok(())
}

/// The text of the task's log, and nothing when it can't be read. It only adds to a warning.
fn read_log(log: &Path) -> String {
    let bytes = fs::read(log).unwrap_or_default();
    String::from_utf8_lossy(&bytes).into_owned()
}

fn answers_within(data: &Path, limit: Duration) -> bool {
    wait_until(limit, || {
        control::ask::<Status>(data, &Request::Status).is_ok()
    })
}

fn wait_until(limit: Duration, is_ready: impl Fn() -> bool) -> bool {
    let deadline = Instant::now() + limit;
    while !is_ready() {
        if Instant::now() >= deadline {
            return false;
        }
        thread::sleep(LOOK_EVERY);
    }
    true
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
