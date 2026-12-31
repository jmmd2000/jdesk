//! Starts an agent's process in a scope of its own, and carries its lines.

use std::collections::HashMap;
use std::fs;
use std::path::Path;
use std::process::Stdio;

use jdesk_core::agent::AgentCommand;
use tokio::io::{AsyncBufReadExt, AsyncRead, AsyncWriteExt, BufReader};
use tokio::process::{Child, ChildStdin, Command};

use crate::error::HelperError;

/// When memory runs out, Linux ends the process with the highest value first. A user service has 200.
const OUT_OF_MEMORY_SCORE: &str = "800";
/// How long the processes of a scope get to end by themselves before they are killed.
const STOP_LIMIT: &str = "--property=TimeoutStopSec=5";
/// What systemd needs to find the user's own instance of it.
const RUNTIME_FOLDER: &str = "XDG_RUNTIME_DIR";

/// Starts the agent in `folder`. `systemd-run` puts itself in a new scope and then becomes the agent,
/// so the process here is the agent's own and its pipes lead straight to it.
pub fn start(
    command: &AgentCommand,
    environment: HashMap<String, String>,
    folder: &Path,
    scope: &str,
) -> Result<Child, HelperError> {
    let mut run = Command::new("systemd-run");
    run.args(["--user", "--scope", "--collect", "--quiet"])
        .args(["--expand-environment=no", STOP_LIMIT])
        .args(["--description=The agent of one jdesk chat", "--unit", scope])
        .arg("--")
        .arg(&command.program)
        .args(&command.arguments)
        .env_clear()
        .envs(std::env::var_os(RUNTIME_FOLDER).map(|value| (RUNTIME_FOLDER, value)))
        .envs(environment)
        .envs(&command.environment)
        .current_dir(folder)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let child = run.spawn().map_err(|error| HelperError::Command {
        command: format!("systemd-run {}", command.program),
        reason: error.to_string(),
    })?;
    if let Some(process_id) = child.id() {
        let file = format!("/proc/{process_id}/oom_score_adj");
        // Best effort: the process may have ended already, and its exit is told in its own way.
        let _ = fs::write(file, OUT_OF_MEMORY_SCORE);
    }
    Ok(child)
}

/// Reads an agent's output line by line.
pub struct LineReader<Output> {
    reader: BufReader<Output>,
    bytes: Vec<u8>,
}

impl<Output: AsyncRead + Unpin> LineReader<Output> {
    pub fn new(output: Output) -> LineReader<Output> {
        LineReader {
            reader: BufReader::new(output),
            bytes: Vec::new(),
        }
    }

    /// The next line without its line ending. `None` once the output has ended.
    pub async fn next(&mut self) -> Option<String> {
        self.bytes.clear();
        let count = self.reader.read_until(b'\n', &mut self.bytes).await.ok()?;
        if count == 0 {
            return None;
        }
        if self.bytes.last() == Some(&b'\n') {
            self.bytes.pop();
        }
        Some(String::from_utf8_lossy(&self.bytes).into_owned())
    }
}

/// Fails when the agent has closed its input. Its exit then says why.
pub async fn write_line(input: &mut ChildStdin, line: &str) -> std::io::Result<()> {
    input.write_all(line.as_bytes()).await?;
    input.write_all(b"\n").await?;
    input.flush().await
}
