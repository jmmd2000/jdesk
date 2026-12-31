//! Starts an agent's process in a scope of its own, and carries its lines.

use std::collections::HashMap;
use std::fs;
use std::os::unix::process::ExitStatusExt;
use std::path::Path;
use std::process::Stdio;
use std::time::Duration;

use jdesk_core::agent::AgentCommand;
use tokio::io::{AsyncBufReadExt, AsyncRead, AsyncWriteExt, BufReader};
use tokio::process::{Child, ChildStdin, Command};
use tokio::sync::{oneshot, watch};
use tokio::time::{Instant, sleep, timeout};

use crate::error::HelperError;

/// When memory runs out, Linux ends the process with the highest value first. A user service has 200.
const OUT_OF_MEMORY_SCORE: &str = "800";
/// How long the processes of a scope get to end by themselves before they are killed.
const STOP_LIMIT: &str = "--property=TimeoutStopSec=5";
const SIGKILL: i32 = 9;
/// How long Linux may take to end a process that has been killed.
const KILL_LIMIT: Duration = Duration::from_secs(2);
/// How long the lines that come after the agent's exit may take.
const LAST_LINES_LIMIT: Duration = Duration::from_secs(1);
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
        .stderr(Stdio::piped())
        .kill_on_drop(true);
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

/// The process that `start` gave. Dropping this kills it, but not what it has started: the scope holds that.
pub struct AgentProcess {
    /// The process is killed once this is dropped.
    keep: Option<oneshot::Sender<()>>,
    exit: ExitWatch,
}

/// The end of a process.
#[derive(Debug, Clone, Copy)]
pub struct Exit {
    /// `None` for one that was killed.
    pub code: Option<i32>,
    /// Whether it was ended with SIGKILL, by the helper or by systemd.
    pub was_killed: bool,
    pub at: Instant,
}

/// Hears of the end of a process. Every clone hears of it.
#[derive(Clone)]
pub struct ExitWatch {
    news: watch::Receiver<Option<Exit>>,
}

impl ExitWatch {
    /// Waits for the end of the process. Returns at once when it has ended already.
    pub async fn wait(&mut self) -> Exit {
        let news = self.news.wait_for(Option::is_some).await;
        // It is an error only when the runtime stops.
        let exit = news.ok().and_then(|exit| *exit);
        exit.unwrap_or(Exit {
            code: None,
            was_killed: false,
            at: Instant::now(),
        })
    }

    /// When the process ended. `None` while it runs.
    fn ended_at(&self) -> Option<Instant> {
        self.news.borrow().map(|exit| exit.at)
    }
}

impl AgentProcess {
    /// Waits for the end of the process on a task of its own.
    pub fn hold(mut child: Child) -> AgentProcess {
        let (keep, dropped) = oneshot::channel::<()>();
        let (tell, news) = watch::channel(None);
        tokio::spawn(async move {
            let status = tokio::select! {
                status = child.wait() => status,
                _ = dropped => {
                    // Fails only for a process that has ended.
                    let _ = child.start_kill();
                    child.wait().await
                }
            };
            let status = status.ok();
            let exit = Exit {
                code: status.and_then(|status| status.code()),
                was_killed: status.and_then(|status| status.signal()) == Some(SIGKILL),
                at: Instant::now(),
            };
            tell.send_replace(Some(exit));
        });
        AgentProcess {
            keep: Some(keep),
            exit: ExitWatch { news },
        }
    }

    pub fn exit(&self) -> ExitWatch {
        self.exit.clone()
    }

    /// Kills the process, if it still runs, and waits until it is gone. Gives whether it was ended with SIGKILL.
    pub async fn end(&mut self) -> bool {
        self.keep = None;
        // One that Linux can't end yet will never run again.
        let ended = timeout(KILL_LIMIT, self.exit.wait()).await;
        ended.map_or(true, |exit| exit.was_killed)
    }
}

/// Reads an agent's output line by line.
///
/// A process that the agent left can hold the output open. So after the agent's exit the reader waits for more lines
/// for a second in all. What the agent wrote before its exit is there already and takes no waiting.
pub struct LineReader<Output> {
    reader: BufReader<Output>,
    bytes: Vec<u8>,
    exit: ExitWatch,
    /// How long the reader may still wait after the exit.
    patience: Duration,
}

impl<Output: AsyncRead + Unpin> LineReader<Output> {
    pub fn new(output: Output, exit: ExitWatch) -> LineReader<Output> {
        LineReader {
            reader: BufReader::new(output),
            bytes: Vec::new(),
            exit,
            patience: LAST_LINES_LIMIT,
        }
    }

    /// The next line without its line ending. `None` once no more will come.
    pub async fn next(&mut self) -> Option<String> {
        self.bytes.clear();
        let asked_at = Instant::now();
        let mut exit = self.exit.clone();
        let patience = self.patience;
        let out_of_patience = async {
            exit.wait().await;
            sleep(patience).await;
        };
        tokio::select! {
            biased;
            read = self.reader.read_until(b'\n', &mut self.bytes) => {
                read.ok()?;
            }
            () = out_of_patience => {}
        }
        if let Some(ended_at) = self.exit.ended_at() {
            let waited = asked_at.elapsed().min(ended_at.elapsed());
            self.patience = self.patience.saturating_sub(waited);
        }
        if self.bytes.is_empty() {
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
