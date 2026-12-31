//! Runs the script `install` of a release in a scratch home folder. The programs it calls are stand-ins, which write how
//! they were called to the file `calls`.

// The lint allows `unwrap` in tests, but it can't tell that the helper functions here are test code.
#![allow(clippy::unwrap_used)]

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;
use std::process::{Command, Output, Stdio};

const SCRIPT: &str = include_str!("../../../packaging/release/install");
const INSTALLED: &str = "home/.local/lib/jdesk/adapters";

/// The file `old_node` makes it an old one.
const NODE: &str = r#"
if [ "$1" = --version ]; then echo v20.11.0; fi
[ ! -f "$ROOT/old_node" ] || [ "$1" = --version ]
"#;

/// Puts a package in the folder that `--dir` names, as pnpm would.
const NPX: &str = r#"
while [ "$1" != --dir ]; do shift; done
mkdir -p "$2/node_modules" && echo fetched > "$2/node_modules/package"
"#;

/// Puts the adapters in place, as `jdesk install` does. The files `chat_works` and `login_path` have its other answers.
const JDESK: &str = r#"
case "$1" in
  may-install) if [ -f "$ROOT/chat_works" ]; then exit 16; else exit 0; fi ;;
  login-path) if [ -f "$ROOT/login_path" ]; then cat "$ROOT/login_path"; exit 0; else exit 1; fi ;;
esac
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
            ("commands/node", NODE),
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
        self.command().output().unwrap()
    }

    fn command(&self) -> Command {
        let commands = self.path("commands");
        let mut command = Command::new(self.path("jdesk/install"));
        command
            .args(["--backup", r"X:\jdesk backup"])
            .env_clear()
            .env("ROOT", self.root.path())
            .env("HOME", self.path("home"))
            .env("WSL_DISTRO_NAME", "Some Distro")
            .env("PATH", format!("{}:/usr/bin:/bin", commands.display()))
            .stdin(Stdio::null());
        command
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
        let calls = release.take_calls("jdesk install");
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

/// The window shows a page of its own for each of these codes, and reads the steps.
#[test]
fn each_stop_has_its_code_and_comes_before_the_step_that_it_stops() {
    let release = Release::new();
    let steps = |output: &Output| {
        let text = String::from_utf8_lossy(&output.stdout).into_owned();
        let steps = text.lines().filter_map(|line| line.strip_prefix("==> "));
        steps.map(str::to_string).collect::<Vec<_>>()
    };

    fs::write(release.path("chat_works"), "").unwrap();
    let output = release.run();
    assert_eq!(output.status.code(), Some(16));
    assert_eq!(steps(&output), ["Check"]);
    fs::remove_file(release.path("chat_works")).unwrap();

    fs::write(release.path("old_node"), "").unwrap();
    let output = release.run();
    assert_eq!(output.status.code(), Some(13));
    let error = String::from_utf8_lossy(&output.stderr);
    assert!(error.starts_with("Node v20.11.0 is too old."), "{error}");
    fs::remove_file(release.path("old_node")).unwrap();

    release.write_program("commands/npx", "#!/bin/sh\necho no network >&2; exit 1\n");
    let output = release.run();
    assert_eq!(output.status.code(), Some(15));
    assert_eq!(steps(&output), ["Check", "Fetch"]);
    assert!(!release.path(INSTALLED).exists());

    release.write_program("commands/systemctl", "#!/bin/sh\nexit 1\n");
    assert_eq!(release.run().status.code(), Some(11));

    let release = Release::new();
    assert_eq!(steps(&release.run()), ["Check", "Fetch", "Install"]);
    assert_eq!(steps(&release.run()), ["Check", "Install"]);
}

#[test]
fn finds_node_on_the_path_of_the_login_shell_when_no_terminal_runs_it() {
    let release = Release::new();
    fs::create_dir(release.path("managed")).unwrap();
    fs::rename(release.path("commands/node"), release.path("managed/node")).unwrap();
    // No other Node of this PC may be found.
    let own = format!("{}:/bin-of-nothing", release.path("commands").display());
    for name in [
        "uname", "bash", "sh", "dirname", "cat", "cmp", "mkdir", "mktemp", "rm", "cp", "mv", "echo",
    ] {
        let found = ["/usr/bin", "/bin"].map(|folder| PathBuf::from(folder).join(name));
        let found = found.into_iter().find(|path| path.exists()).unwrap();
        std::os::unix::fs::symlink(found, release.path("commands").join(name)).unwrap();
    }
    let run = || {
        let mut command = release.command();
        command.env("PATH", &own).output().unwrap()
    };
    assert_eq!(run().status.code(), Some(12));

    let login = format!("{}:{own}", release.path("managed").display());
    fs::write(release.path("login_path"), login).unwrap();
    let output = run();
    assert!(output.status.success(), "{output:?}");
}
