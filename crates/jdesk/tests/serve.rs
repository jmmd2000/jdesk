//! Runs `jdesk serve` as a process, the way the service does.

// The lint allows `unwrap` in tests, but it can't tell that the helper functions here are test code.
#![allow(clippy::unwrap_used)]

mod common;

use std::fs;
use std::os::unix::net::UnixStream;
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::thread;
use std::time::Duration;

use common::{command, log_text, stop, wait_for_log};

fn start(data: &Path) -> Child {
    command(data)
        .arg("serve")
        .stderr(Stdio::null())
        .spawn()
        .unwrap()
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

/// Without a pause, a helper with no file descriptors left fails to take the same connection thousands of times.
#[test]
fn a_helper_with_no_file_descriptors_left_waits_and_then_goes_on() {
    let parent = tempfile::tempdir().unwrap();
    let data = parent.path().join("jdesk_test");
    let limited = command(&data);
    let program = limited.get_program().to_owned();
    let mut shell = Command::new("/bin/sh");
    shell
        .args(["-c", "ulimit -n 40; exec \"$0\" serve"])
        .arg(program)
        .env_clear()
        .stderr(Stdio::null());
    for (name, value) in limited.get_envs() {
        shell.env(name, value.unwrap());
    }
    let helper = shell.spawn().unwrap();
    wait_for_log(&data, "backed up to");

    let socket = data.join("helper.sock");
    let connections: Vec<UnixStream> = (0..60)
        .map(|_| UnixStream::connect(&socket).unwrap())
        .collect();
    wait_for_log(&data, "could not take a connection");
    thread::sleep(Duration::from_millis(1500));
    let failures = log_text(&data)
        .matches("could not take a connection")
        .count();
    drop(connections);
    let status = command(&data).arg("status").output().unwrap();
    assert!(stop(helper, "-TERM").success());

    // None at all means that the log grew past its limit in that time.
    assert!(
        (1..=4).contains(&failures),
        "it tried {failures} times in 1.5 seconds"
    );
    assert!(status.status.success());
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
    let status = || command(&data).arg("status").output().unwrap();

    let helper = start(&data);
    wait_for_log(&data, "backed up to");
    let running = status();
    assert!(stop(helper, "-TERM").success());

    assert!(running.status.success());
    let report = String::from_utf8_lossy(&running.stdout).into_owned();
    assert!(report.contains("meta"), "the report was: {report}");
    let port = common::port(&data);
    assert!(report.contains(&format!("http://127.0.0.1:{port}")));
    assert!(report.contains("Backups are inside the data folder"));

    let stopped = status();
    assert!(!stopped.status.success());
    assert!(String::from_utf8_lossy(&stopped.stderr).contains("no jdesk is running"));
}
