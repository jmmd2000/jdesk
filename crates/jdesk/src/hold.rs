//! `jdesk hold`: starts the helper from a WSL session and keeps that session open.
//!
//! The Windows start task runs it. While it runs, WSL keeps the distro up. A session gets a few variables
//! from WSL that a service does not, so they go to the service in a file before the helper starts.

use std::fs;
use std::io::Write;
use std::os::unix::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};
use std::thread;
use std::time::Duration;

use crate::command;
use crate::config::ConfigError;
use crate::environment_file;
use crate::error::HelperError;

/// WSL_INTEROP lets a Linux program start a Windows one, and PATH holds the Windows folders.
/// The `code` command reads WSL_DISTRO_NAME to know it is in WSL.
const SESSION_VARIABLES: [&str; 3] = ["WSL_INTEROP", "WSL_DISTRO_NAME", "PATH"];
pub const SERVICE: &str = "jdesk.service";
const LOOK_EVERY: Duration = Duration::from_secs(5);

/// The file that carries the session's variables to the service. The unit reads it.
/// `runtime_folder` is the user's own folder under `/run`, which is empty after each boot.
pub fn session_file(runtime_folder: &Path) -> PathBuf {
    runtime_folder.join("jdesk/windows.env")
}

/// Starts the helper and waits. Returns when a newer session has replaced the file,
/// or when the uninstaller has removed it.
pub fn hold() -> Result<(), HelperError> {
    let runtime_folder =
        std::env::var("XDG_RUNTIME_DIR").map_err(|_| ConfigError::Missing("XDG_RUNTIME_DIR"))?;
    let file = session_file(Path::new(&runtime_folder));
    let mut text = String::new();
    for name in SESSION_VARIABLES {
        let value = std::env::var(name).map_err(|_| ConfigError::Missing(name))?;
        text.push_str(&environment_file::line(name, &value));
    }

    write_whole(&file, &text)?;
    command::run("systemctl", &["--user", "start", SERVICE])?;

    while fs::read_to_string(&file).is_ok_and(|current| current == text) {
        thread::sleep(LOOK_EVERY);
    }
    Ok(())
}

/// Writes the file under another name first, so the service never reads half of it.
fn write_whole(file: &Path, text: &str) -> Result<(), HelperError> {
    if let Some(folder) = file.parent() {
        fs::create_dir_all(folder).map_err(HelperError::io("create", folder))?;
    }
    let partial = file.with_extension("partial");
    fs::OpenOptions::new()
        .create(true)
        .truncate(true)
        .write(true)
        .mode(0o600)
        .open(&partial)
        .and_then(|mut handle| handle.write_all(text.as_bytes()))
        .map_err(HelperError::io("write", &partial))?;
    fs::rename(&partial, file).map_err(HelperError::io("rename", &partial))
}
