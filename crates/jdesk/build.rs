//! Puts the commit and the time of the build into the program, for the health route.

use std::process::Command;

use time::OffsetDateTime;

fn main() {
    let commit = git(&["rev-parse", "--short", "HEAD"]).unwrap_or_else(|| "unknown".to_string());
    println!("cargo:rustc-env=JDESK_GIT_SHA={commit}");

    let now = OffsetDateTime::now_utc();
    println!(
        "cargo:rustc-env=JDESK_BUILT_AT={}T{:02}:{:02}:{:02}Z",
        now.date(),
        now.hour(),
        now.minute(),
        now.second()
    );

    // Runs again after a change to any crate, and after a commit or a checkout, which both add to git's log.
    println!("cargo:rerun-if-changed=..");
    if let Some(log) = git(&[
        "rev-parse",
        "--path-format=absolute",
        "--git-path",
        "logs/HEAD",
    ]) {
        println!("cargo:rerun-if-changed={log}");
    }
}

fn git(arguments: &[&str]) -> Option<String> {
    let output = Command::new("git").args(arguments).output().ok()?;
    let text = String::from_utf8(output.stdout).ok()?;
    output.status.success().then(|| text.trim().to_string())
}
