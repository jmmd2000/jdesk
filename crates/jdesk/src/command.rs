//! Runs an outside command and reads what it prints.

use std::process::{Command, Stdio};

use crate::error::HelperError;

/// Runs `program`, found on the `PATH`, and returns its output without the last line ending.
/// Fails when it can't start or does not exit cleanly.
pub fn run(program: &str, arguments: &[&str]) -> Result<String, HelperError> {
    let failed = |reason: String| HelperError::Command {
        command: format!("{program} {}", arguments.join(" ")),
        reason,
    };
    let output = Command::new(program)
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
