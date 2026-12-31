//! Runs `jdesk serve` as a process, the way the service does.

// The lint allows `unwrap` in tests, but it can't tell that the helper functions here are test code.
#![allow(clippy::unwrap_used)]

use std::fs;
use std::path::Path;
use std::process::{Child, Command, ExitStatus, Stdio};
use std::thread;
use std::time::{Duration, Instant};

fn start(data: &Path) -> Child {
    Command::new(env!("CARGO_BIN_EXE_jdesk"))
        .arg("serve")
        .env_clear()
        .env("JDESK_INSTANCE", "test")
        .env("JDESK_DATA", data)
        .env("SHELL", "/bin/sh")
        .env("PATH", "/usr/bin:/bin")
        .stderr(Stdio::null())
        .spawn()
        .unwrap()
}

fn log_text(data: &Path) -> String {
    fs::read_to_string(data.join("logs/helper.log")).unwrap_or_default()
}

fn wait_for_log(data: &Path, text: &str) {
    let deadline = Instant::now() + Duration::from_secs(10);
    while !log_text(data).contains(text) {
        assert!(
            Instant::now() < deadline,
            "the log never said {text:?}. It holds: {}",
            log_text(data)
        );
        thread::sleep(Duration::from_millis(20));
    }
}

fn stop(mut helper: Child, signal: &str) -> ExitStatus {
    let killed = Command::new("kill")
        .arg(signal)
        .arg(helper.id().to_string())
        .status()
        .unwrap();
    assert!(killed.success());
    helper.wait().unwrap()
}

#[test]
fn starts_makes_a_backup_and_stops_cleanly() {
    let parent = tempfile::tempdir().unwrap();
    let data = parent.path().join("jdesk_test");

    let helper = start(&data);
    wait_for_log(&data, "backed up to");
    let status = stop(helper, "-TERM");

    assert!(status.success());
    let log = log_text(&data);
    assert!(log.contains("ready"));
    assert!(!log.contains("the login shell did not answer"));
    assert!(log.contains("stopped"));
    assert!(!log.contains("did not stop cleanly"));
    assert_eq!(fs::read_dir(data.join("backups/daily")).unwrap().count(), 1);
}

#[test]
fn a_second_helper_on_one_folder_is_refused() {
    let parent = tempfile::tempdir().unwrap();
    let data = parent.path().join("jdesk_test");

    let first = start(&data);
    wait_for_log(&data, "ready");
    let second = start(&data).wait().unwrap();
    assert!(!second.success());

    assert!(stop(first, "-TERM").success());
}

#[test]
fn checks_the_database_after_a_run_that_was_killed() {
    let parent = tempfile::tempdir().unwrap();
    let data = parent.path().join("jdesk_test");

    let first = start(&data);
    wait_for_log(&data, "ready");
    stop(first, "-KILL");

    let second = start(&data);
    wait_for_log(&data, "did not stop cleanly");
    assert!(stop(second, "-TERM").success());
}

#[test]
fn stops_with_a_clear_error_when_a_setting_is_missing() {
    let output = Command::new(env!("CARGO_BIN_EXE_jdesk"))
        .arg("serve")
        .env_clear()
        .output()
        .unwrap();
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("JDESK_INSTANCE is not set"));
}

#[test]
fn status_reports_the_running_helper_and_fails_when_none_runs() {
    let parent = tempfile::tempdir().unwrap();
    let data = parent.path().join("jdesk_test");
    let status = || {
        Command::new(env!("CARGO_BIN_EXE_jdesk"))
            .arg("status")
            .env_clear()
            .env("JDESK_INSTANCE", "test")
            .env("JDESK_DATA", &data)
            .output()
            .unwrap()
    };

    let helper = start(&data);
    wait_for_log(&data, "backed up to");
    let running = status();
    assert!(stop(helper, "-TERM").success());

    assert!(running.status.success());
    let report = String::from_utf8_lossy(&running.stdout).into_owned();
    assert!(report.contains("meta"), "the report was: {report}");
    assert!(report.contains("Backups are inside the data folder"));

    let stopped = status();
    assert!(!stopped.status.success());
    assert!(String::from_utf8_lossy(&stopped.stderr).contains("no jdesk is running"));
}
