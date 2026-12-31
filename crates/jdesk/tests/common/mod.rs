//! Starts and stops `jdesk serve` as a process, on a data folder of the test's own.

use std::fs;
use std::path::Path;
use std::process::{Child, Command, ExitStatus};
use std::thread;
use std::time::{Duration, Instant};

/// The command with a clean environment for a test instance, on any free port.
pub fn command(data: &Path) -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_jdesk"));
    command
        .env_clear()
        .env("JDESK_INSTANCE", "test")
        .env("JDESK_DATA", data)
        .env("SHELL", "/bin/sh")
        .env("PATH", "/usr/bin:/bin");
    // systemd's own instance for the user is found through it.
    if let Some(folder) = std::env::var_os("XDG_RUNTIME_DIR") {
        command.env("XDG_RUNTIME_DIR", folder);
    }
    command
}

pub fn log_text(data: &Path) -> String {
    fs::read_to_string(data.join("logs/helper.log")).unwrap_or_default()
}

/// A helper that starts on a new folder waits for the disk about 50 times. With other builds writing, that can take more
/// than 10 seconds.
const LONGEST_LOG_WAIT: Duration = Duration::from_secs(60);

pub fn wait_for_log(data: &Path, text: &str) {
    let deadline = Instant::now() + LONGEST_LOG_WAIT;
    while !log_text(data).contains(text) {
        assert!(
            Instant::now() < deadline,
            "the log never said {text:?}. It holds: {}",
            log_text(data)
        );
        thread::sleep(Duration::from_millis(20));
    }
}

/// The port the last helper on this folder got, read from its log.
pub fn port(data: &Path) -> u16 {
    let log = log_text(data);
    let (_, after) = log.rsplit_once("address http://127.0.0.1:").unwrap();
    after.split(',').next().unwrap().parse().unwrap()
}

pub fn stop(mut helper: Child, signal: &str) -> ExitStatus {
    let killed = Command::new("kill")
        .arg(signal)
        .arg(helper.id().to_string())
        .status()
        .unwrap();
    assert!(killed.success());
    helper.wait().unwrap()
}
