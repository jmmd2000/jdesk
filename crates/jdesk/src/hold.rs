//! `jdesk hold`: starts the helper from a WSL session and keeps that session open.
//!
//! The Windows start task runs it. While it runs, WSL keeps the distro up. A session gets a few variables
//! from WSL that a service does not, so they go to the service in a file before the helper starts. A helper that
//! already runs reads the file again when it needs them. Without the task, whoever starts the helper writes the file.

use std::fs;
use std::path::{Path, PathBuf};
use std::thread;
use std::time::Duration;

use crate::command;
use crate::config::ConfigError;
use crate::environment_file;
use crate::error::HelperError;
use crate::private_file;

/// Lets a Linux program start a Windows one through this session. A program without it goes through the distro itself.
pub const SESSION: &str = "WSL_INTEROP";
/// PATH holds the Windows folders. The `code` command reads WSL_DISTRO_NAME to know it is in WSL.
const LASTING_VARIABLES: [&str; 2] = ["WSL_DISTRO_NAME", "PATH"];
pub const SERVICE: &str = "jdesk.service";
const LOOK_EVERY: Duration = Duration::from_secs(5);

/// The file that carries the session's variables to the service. The unit reads it.
/// `runtime_folder` is the user's own folder under `/run`, which is empty after each boot.
pub fn session_file(runtime_folder: &Path) -> PathBuf {
    runtime_folder.join("jdesk/windows.env")
}

fn own_session_file() -> Result<PathBuf, HelperError> {
    let folder =
        std::env::var("XDG_RUNTIME_DIR").map_err(|_| ConfigError::Missing("XDG_RUNTIME_DIR"))?;
    Ok(session_file(Path::new(&folder)))
}

/// Starts the helper and waits. Returns when a newer session has replaced the file,
/// or when the task has been turned off.
pub fn hold() -> Result<(), HelperError> {
    let file = own_session_file()?;
    let session = std::env::var(SESSION).map_err(|_| ConfigError::Missing(SESSION))?;
    let text = environment_file::line(SESSION, &session) + &lasting_lines()?;
    write(&file, &text)?;
    command::run("systemctl", &["--user", "start", SERVICE])?;

    while fs::read_to_string(&file).is_ok_and(|current| current == text) {
        thread::sleep(LOOK_EVERY);
    }
    Ok(())
}

/// Whether the session that wrote the file is still open.
pub fn is_held(file: &Path) -> bool {
    let text = fs::read_to_string(file).unwrap_or_default();
    let variables = environment_file::variables(&text);
    let session = variables.get(SESSION);
    session.is_some_and(|session| Path::new(session).exists())
}

/// Takes the session out of the file, which ends `jdesk hold`. The rest is still true without it.
pub fn release(file: &Path) -> Result<(), HelperError> {
    match fs::read_to_string(file) {
        Ok(text) => write(file, &environment_file::with_setting(&text, SESSION, None)),
        Err(_) => Ok(()),
    }
}

/// Starts the helper from a terminal or from the window, when the task has not done it.
pub fn start_helper() -> Result<(), HelperError> {
    write_lasting_variables()?;
    need_user_systemd()?;
    command::run("systemctl", &["--user", "start", SERVICE])?;
    Ok(())
}

/// Writes what the service has to know of WSL, unless an open session has written it.
pub fn write_lasting_variables() -> Result<(), HelperError> {
    let file = own_session_file()?;
    if is_held(&file) {
        return Ok(());
    }
    write(&file, &lasting_lines()?)
}

/// Fails when the user's own systemd doesn't run. WSL starts it once, when the distro starts, and that can go wrong.
pub fn need_user_systemd() -> Result<(), HelperError> {
    let answer = command::run("systemctl", &["--user", "show-environment"]);
    answer.map(|_| ()).map_err(|_| HelperError::NoUserSystemd)
}

fn lasting_lines() -> Result<String, HelperError> {
    let mut lines = String::new();
    for name in LASTING_VARIABLES {
        let value = std::env::var(name).map_err(|_| ConfigError::Missing(name))?;
        lines.push_str(&environment_file::line(name, &value));
    }
    Ok(lines)
}

fn write(file: &Path, text: &str) -> Result<(), HelperError> {
    if let Some(folder) = file.parent() {
        fs::create_dir_all(folder).map_err(HelperError::io("create", folder))?;
    }
    private_file::write(file, text)
}
