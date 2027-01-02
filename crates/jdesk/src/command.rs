//! Runs an outside command and reads what it prints.

use std::collections::HashMap;
use std::process::{Command, Stdio};
use std::time::Duration;

use crate::error::HelperError;

const TIMEOUT: &str = "/usr/bin/timeout";
/// How it ends when it had to stop its command.
const STOPPED_BY_TIMEOUT: i32 = 124;

/// Whether a program of this name is on the `PATH`.
pub fn is_installed(program: &str) -> bool {
    let folders = std::env::var_os("PATH").unwrap_or_default();
    std::env::split_paths(&folders).any(|folder| folder.join(program).is_file())
}

/// Runs `program`, found on the `PATH`, and returns its output without the last line ending.
/// Fails when it can't start or does not exit cleanly.
pub fn run(program: &str, arguments: &[&str]) -> Result<String, HelperError> {
    let mut command = Command::new(program);
    command.args(arguments);
    finish(command, &format!("{program} {}", arguments.join(" ")))
}

/// Runs a Windows program, which WSL can go on waiting for after it has ended. It is stopped after `limit`.
/// `environment` takes the place of this program's own.
pub fn run_windows(
    program: &str,
    arguments: &[&str],
    environment: Option<&HashMap<String, String>>,
    limit: Duration,
) -> Result<String, HelperError> {
    let mut command = Command::new(TIMEOUT);
    if let Some(environment) = environment {
        command.env_clear().envs(environment);
    }
    command
        .arg(format!("{}s", limit.as_secs_f64()))
        .arg(program)
        .args(arguments);
    finish(command, &format!("{program} {}", arguments.join(" ")))
}

fn finish(mut command: Command, shown: &str) -> Result<String, HelperError> {
    let failed = |reason: String| HelperError::Command {
        command: shown.to_string(),
        reason,
    };
    let output = command
        .stdin(Stdio::null())
        .output()
        .map_err(|error| failed(error.to_string()))?;
    if output.status.code() == Some(STOPPED_BY_TIMEOUT) {
        return Err(HelperError::NoAnswer(shown.to_string()));
    }
    if !output.status.success() {
        let reason = String::from_utf8_lossy(&output.stderr).trim().to_string();
        return Err(failed(format!("{}. {reason}", output.status)));
    }
    Ok(String::from_utf8_lossy(&output.stdout)
        .trim_end()
        .to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_windows_program_that_does_not_end_is_stopped() {
        let limit = Duration::from_millis(50);
        let stopped = run_windows("sleep", &["30"], None, limit);
        assert!(matches!(stopped, Err(HelperError::NoAnswer(_))));
        let said = run_windows("echo", &["fern"], None, Duration::from_secs(10));
        assert_eq!(said.unwrap(), "fern");
    }
}
