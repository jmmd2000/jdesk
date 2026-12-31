//! Runs an outside command and reads what it prints.

use std::collections::HashMap;
use std::process::{Command, Stdio};

use crate::error::HelperError;

/// Whether a program of this name is on the `PATH`.
pub fn is_installed(program: &str) -> bool {
    let folders = std::env::var_os("PATH").unwrap_or_default();
    std::env::split_paths(&folders).any(|folder| folder.join(program).is_file())
}

/// Runs `program`, found on the `PATH`, and returns its output without the last line ending.
/// Fails when it can't start or does not exit cleanly.
pub fn run(program: &str, arguments: &[&str]) -> Result<String, HelperError> {
    run_with(program, arguments, None)
}

/// The same with these environment variables in place of this program's own.
pub fn run_with(
    program: &str,
    arguments: &[&str],
    environment: Option<&HashMap<String, String>>,
) -> Result<String, HelperError> {
    let failed = |reason: String| HelperError::Command {
        command: format!("{program} {}", arguments.join(" ")),
        reason,
    };
    let mut command = Command::new(program);
    if let Some(environment) = environment {
        command.env_clear().envs(environment);
    }
    let output = command
        .args(arguments)
        .stdin(Stdio::null())
        .output()
        .map_err(|error| failed(error.to_string()))?;
    if !output.status.success() {
        let reason = String::from_utf8_lossy(&output.stderr).trim().to_string();
        return Err(failed(format!("{}. {reason}", output.status)));
    }
    Ok(String::from_utf8_lossy(&output.stdout)
        .trim_end()
        .to_string())
}
