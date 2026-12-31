//! Asks `git` about a folder.

use std::path::Path;
use std::process::Stdio;
use std::time::Duration;

use tokio::process::Command;

const LIMIT: Duration = Duration::from_secs(10);

/// Runs `git` in the folder and gives what it printed. `None` when it fails, such as outside a repo, or takes too long.
///
/// The folder may hold anything, and a repo's own settings can name a program that `git` starts to look for changes.
/// That one is turned off here.
pub async fn run(folder: &Path, arguments: &[&str]) -> Option<Vec<u8>> {
    let run = Command::new("git")
        .arg("-C")
        .arg(folder)
        .args(["-c", "core.fsmonitor=false"])
        .args(arguments)
        .env("GIT_OPTIONAL_LOCKS", "0")
        .env("GIT_TERMINAL_PROMPT", "0")
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .kill_on_drop(true)
        .output();
    let output = tokio::time::timeout(LIMIT, run).await.ok()?.ok()?;
    output.status.success().then_some(output.stdout)
}

/// Runs `git` for its text, without the last line ending. `None` when it prints nothing.
pub async fn line(folder: &Path, arguments: &[&str]) -> Option<String> {
    let output = String::from_utf8(run(folder, arguments).await?).ok()?;
    let line = output.trim_end_matches('\n');
    (!line.is_empty()).then(|| line.to_string())
}
