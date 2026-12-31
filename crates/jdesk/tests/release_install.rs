//! Runs the script `install` of a release in a scratch home folder. The programs it calls are stand-ins, which write how
//! they were called to the file `calls`.

// The lint allows `unwrap` in tests, but it can't tell that the helper functions here are test code.
#![allow(clippy::unwrap_used)]

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;
use std::process::{Command, Output};

const SCRIPT: &str = include_str!("../../../packaging/release/install");
const INSTALLED: &str = "home/.local/lib/jdesk/adapters";

/// Puts a package in the folder that `--dir` names, as pnpm would.
const NPX: &str = r#"
while [ "$1" != --dir ]; do shift; done
mkdir -p "$2/node_modules" && echo fetched > "$2/node_modules/package"
"#;

/// Puts the adapters in place, as `jdesk install` does.
const JDESK: &str = r#"
while [ "$1" != --adapters ]; do shift; done
new="$HOME/.local/lib/jdesk/adapters.new"
mkdir -p "$new" && cp -r "$2/." "$new"
rm -rf "$HOME/.local/lib/jdesk/adapters" && mv "$new" "$HOME/.local/lib/jdesk/adapters"
"#;

struct Release {
    root: tempfile::TempDir,
}

impl Release {
    fn new() -> Release {
        let release = Release {
            root: tempfile::tempdir().unwrap(),
        };
        for folder in ["home", "commands", "jdesk/adapters", "jdesk/interface"] {
            fs::create_dir_all(release.path(folder)).unwrap();
        }
        fs::write(release.path("jdesk/adapters/package-manager"), "pnpm@1").unwrap();
        release.list("first list");
        release.write_program("jdesk/install", SCRIPT);
        for (name, body) in [
            ("commands/node", ""),
            ("commands/systemctl", ""),
            ("commands/powershell.exe", ""),
            ("commands/npx", NPX),
            ("jdesk/jdesk", JDESK),
        ] {
            let record = r#"printf '%s\n' "${0##*/} $*" >> "$ROOT/calls""#;
            release.write_program(name, &format!("#!/bin/sh\n{record}\n{body}"));
        }
        release
    }

    fn path(&self, relative: &str) -> PathBuf {
        self.root.path().join(relative)
    }

    fn write_program(&self, relative: &str, text: &str) {
        let path = self.path(relative);
        fs::write(&path, text).unwrap();
        fs::set_permissions(path, fs::Permissions::from_mode(0o755)).unwrap();
    }

    /// Changes the lockfile that the release holds.
    fn list(&self, text: &str) {
        fs::write(self.path("jdesk/adapters/pnpm-lock.yaml"), text).unwrap();
    }

    fn run(&self) -> Output {
        let commands = self.path("commands");
        Command::new(self.path("jdesk/install"))
            .args(["--backup", r"X:\jdesk backup"])
            .env_clear()
            .env("ROOT", self.root.path())
            .env("HOME", self.path("home"))
            .env("WSL_DISTRO_NAME", "Some Distro")
            .env("PATH", format!("{}:/usr/bin:/bin", commands.display()))
            .output()
            .unwrap()
    }

    /// The calls of one program since the last look.
    fn take_calls(&self, program: &str) -> Vec<String> {
        let calls = fs::read_to_string(self.path("calls")).unwrap_or_default();
        let _ = fs::remove_file(self.path("calls"));
        let of_program = calls.lines().filter(|call| call.starts_with(program));
        of_program.map(str::to_string).collect()
    }
}

#[test]
fn fetches_the_adapters_only_when_the_installed_ones_are_others() {
    let release = Release::new();
    let fetches = || {
        let output = release.run();
        assert!(output.status.success(), "{output:?}");
        assert!(
            release
                .path(INSTALLED)
                .join("node_modules/package")
                .exists()
        );
        release.take_calls("npx").len()
    };
    assert_eq!(fetches(), 1);
    assert_eq!(fetches(), 0);
    release.list("second list");
    assert_eq!(fetches(), 1);
    // An install from the repo leaves no list.
    fs::remove_file(release.path(INSTALLED).join("pnpm-lock.yaml")).unwrap();
    assert_eq!(fetches(), 1);
    assert_eq!(
        fs::read_dir(release.path("home/.cache")).unwrap().count(),
        0
    );
}

#[test]
fn passes_the_arguments_on_with_and_without_a_fetch() {
    let release = Release::new();
    for _ in 0..2 {
        assert!(release.run().status.success());
        let calls = release.take_calls("jdesk");
        assert!(calls[0].ends_with(r"--backup X:\jdesk backup"), "{calls:?}");
    }
}

#[test]
fn stops_before_any_change_when_wsl_can_not_start_windows_programs() {
    let release = Release::new();
    // A binary of no kind that Linux knows. WSL may know the marks of a real Windows program.
    release.write_program("commands/powershell.exe", "PE\0\0\u{3}\0\0\0");
    let output = release.run();
    assert!(!output.status.success());
    let error = String::from_utf8_lossy(&output.stderr);
    assert!(error.contains("wsl --shutdown"), "{error}");
    assert!(release.take_calls("npx").is_empty());
    assert_eq!(fs::read_dir(release.path("home")).unwrap().count(), 0);
}
