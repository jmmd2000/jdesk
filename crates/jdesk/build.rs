//! Puts the version, the commit and the time of the build into the program.

use std::fs;
use std::process::Command;

use serde_json::Value;
use time::OffsetDateTime;

/// The one file that says the version of jdesk.
const MANIFEST: &str = "../../package.json";

fn main() {
    println!("cargo:rustc-env=JDESK_VERSION={}", version());
    println!("cargo:rerun-if-changed={MANIFEST}");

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

fn version() -> String {
    let text = fs::read_to_string(MANIFEST).expect("package.json can be read");
    let manifest: Value = serde_json::from_str(&text).expect("package.json is JSON");
    let version = manifest["version"].as_str();
    version.expect("package.json has a version").to_string()
}

fn git(arguments: &[&str]) -> Option<String> {
    let output = Command::new("git").args(arguments).output().ok()?;
    let text = String::from_utf8(output.stdout).ok()?;
    output.status.success().then(|| text.trim().to_string())
}
