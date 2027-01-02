#![allow(clippy::unwrap_used)]

#[path = "common/agent.rs"]
mod agent;
#[path = "common/browser.rs"]
mod browser;
mod common;

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::thread;
use std::time::{Duration, Instant};

use agent::fake_agent;

#[test]
fn a_sign_in_that_rewrites_itself_cannot_keep_starting_the_agent() {
    let home = tempfile::Builder::new().suffix("_test").tempdir().unwrap();
    let script = home.path().join("agent");
    fs::write(
        &script,
        r#"#!/bin/sh
if [ "$1" = codex ]; then
  printf '%s\n' start >> "$HOME/starts"
  touch "$CODEX_HOME/auth.json"
fi
exec "$FAKE_BINARY" "$@"
"#,
    )
    .unwrap();
    fs::set_permissions(&script, fs::Permissions::from_mode(0o700)).unwrap();
    fs::write(home.path().join("auth.json"), "{}").unwrap();
    fs::write(home.path().join("fake-agent.json"), r#"{"commands":[]}"#).unwrap();
    let home_name = home.path().display().to_string();
    let mut helper = browser::Helper::start_with(vec![
        ("HOME", home_name.clone()),
        ("CODEX_HOME", home_name),
        ("FAKE_BINARY", fake_agent()),
        ("FAKE_AGENT_HOME", home.path().display().to_string()),
        ("JDESK_FAKE_AGENT", script.display().to_string()),
        ("JDESK_TEST_FAST_SIGN_INS", "1".to_string()),
    ]);

    let starts = || {
        fs::read_to_string(home.path().join("starts"))
            .unwrap_or_default()
            .lines()
            .count()
    };
    let deadline = Instant::now() + Duration::from_secs(30);
    let warning = "Codex reached the limit for automatic starts";
    while starts() <= 20 && !common::log_text(&helper.data()).contains(warning) {
        assert!(Instant::now() < deadline, "only {} starts", starts());
        thread::sleep(Duration::from_millis(20));
    }
    thread::sleep(Duration::from_millis(300));
    assert_eq!(starts(), 20);
    assert_eq!(common::log_text(&helper.data()).matches(warning).count(), 1);
    let status = common::command(&helper.data())
        .arg("status")
        .output()
        .unwrap();
    assert!(status.status.success());
    assert!(String::from_utf8_lossy(&status.stdout).contains("Codex: 20 (sign-ins: 20)"));
    helper.stop();
}
