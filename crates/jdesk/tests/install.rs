//! Runs `jdesk install` and `jdesk uninstall` in a scratch home folder.
//!
//! The `PATH` holds only fake commands, so nothing here can reach the real systemd or Windows.
//! Each fake writes how it was called to the file `calls`.

// The lint allows `unwrap` in tests, but it can't tell that the helper functions here are test code.
#![allow(clippy::unwrap_used)]

use std::fs;
use std::io::{BufRead, BufReader, Write};
use std::net::TcpListener;
use std::os::unix::fs::PermissionsExt;
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::sync::OnceLock;
use std::sync::atomic::{AtomicU32, Ordering};
use std::thread;
use std::time::{Duration, Instant};

use serde_json::{Value, json};

/// Starts the installed program on `restart`, as systemd would.
/// A helper that doesn't stop is ended by force after 45 seconds, as the unit asks of systemd.
const SYSTEMCTL: &str = r#"
stop_helper() {
  if [ -f "$ROOT/helper.pid" ]; then
    pid=$(/usr/bin/cat "$ROOT/helper.pid")
    kill "$pid" 2> /dev/null
    looks=0
    while kill -0 "$pid" 2> /dev/null; do
      /usr/bin/sleep 0.05
      looks=$((looks + 1))
      if [ "$looks" = 900 ]; then kill -9 "$pid"; fi
    done
    /usr/bin/rm "$ROOT/helper.pid"
  fi
}
case "$2" in
  list-units)
    echo 'init.scope   loaded active running System and Service Manager'
    echo 'dbus.service loaded active running D-Bus User Message Bus'
    if [ -f "$ROOT/helper.pid" ]; then echo 'jdesk.service loaded active running jdesk helper'; fi
    if [ -f "$ROOT/units" ]; then /usr/bin/cat "$ROOT/units"; fi
    ;;
  stop) stop_helper ;;
  show-environment) [ -f "$ROOT/linger" ] || [ ! -f "$ROOT/no_systemd" ] || exit 1 ;;
  start|restart)
    if [ "$2" = start ] && [ -f "$ROOT/helper.pid" ]; then exit; fi
    stop_helper
    JDESK_INSTANCE=daily JDESK_PORT=$(/usr/bin/cat "$ROOT/port") \
      JDESK_ARTEFACT_PORT=$(/usr/bin/cat "$ROOT/artefact_port") SHELL=/usr/bin/false PATH=/usr/bin:/bin \
      "$HOME/.local/bin/jdesk" serve > /dev/null 2>&1 &
    echo $! > "$ROOT/helper.pid"
    ;;
esac
"#;

/// Knows a user only while they are logged in or linger is on, as the real one does. The file `sessions` has the sessions.
const LOGINCTL: &str = r#"
case "$*" in
  show-user*Sessions*) if [ -f "$ROOT/sessions" ]; then /usr/bin/cat "$ROOT/sessions"; fi; exit ;;
esac
case "$1" in
  show-user) if [ -f "$ROOT/linger" ]; then echo yes; else echo 'User ID 1000 is not logged in or lingering' >&2; exit 1; fi ;;
  enable-linger)
    if [ -f "$ROOT/refuse_linger" ]; then echo 'Could not enable linger: Access denied' >&2; exit 1; fi
    : > "$ROOT/linger"
    ;;
  disable-linger) /usr/bin/rm "$ROOT/linger" ;;
esac
"#;

/// `C:\a b` becomes `$ROOT/drive_c/a b`, and a Linux path becomes one under `\\wsl`.
const WSLPATH: &str = r#"
case "$1" in
  -u) printf '%s\n' "$2" | /usr/bin/sed -e 's|\\|/|g' -e "s|^C:|$ROOT/drive_c|" -e "s|^D:|$ROOT/drive_d|" ;;
  -w) printf '%s\n' "\\\\wsl$2" ;;
esac
"#;

/// Answers the question about disks from the file `disks`. The file `task` stands for the start task. Its log is in use
/// until the session is gone from the session file. Registering the task runs `jdesk hold`, as the task would, unless the
/// file `task_error` has what goes wrong.
const POWERSHELL: &str = r#"
case "$*" in
  *LocalApplicationData*) printf '%s\n' 'C:\Users\Some One\AppData\Local' ;;
  *create-backup-folder.ps1*) for last in "$@"; do :; done; /usr/bin/mkdir -p "$(wslpath -u "$last")" ;;
  *remove-task-files.ps1*) if /usr/bin/grep -q WSL_INTEROP "$XDG_RUNTIME_DIR/jdesk/windows.env" 2> /dev/null; then echo 'The log is in use.' >&2; exit 1; fi ;;
  *compare-disks.ps1*) if [ -f "$ROOT/disks" ]; then /usr/bin/cat "$ROOT/disks"; else exit 1; fi ;;
  *register-start-task.ps1*)
    if [ -f "$ROOT/refuse_task" ]; then echo 'Access is denied.' >&2; exit 1; fi
    : > "$ROOT/task"
    if [ -f "$ROOT/task_error" ]; then
      log="$ROOT/drive_c/Users/Some One/AppData/Local/jdesk/start-wsl.log"
      /usr/bin/mkdir -p "$(/usr/bin/dirname "$log")"
      /usr/bin/cat "$ROOT/task_error" >> "$log"
      exit
    fi
    WSL_INTEROP=$ROOT/task "$HOME/.local/bin/jdesk" hold > /dev/null 2>&1 &
    echo $! >> "$ROOT/hold.pids"
    ;;
  *remove-start-task.ps1*) /usr/bin/rm -f "$ROOT/task" ;;
  *read-start-task.ps1*) if [ -f "$ROOT/task" ]; then echo Running; fi ;;
esac
"#;

/// The program without its debug information, which is most of its size. An install copies the program, and each save to
/// disk by a helper then waits until those copies are written.
fn program() -> &'static Path {
    static SMALL: OnceLock<PathBuf> = OnceLock::new();
    SMALL.get_or_init(|| {
        let small = Path::new(env!("CARGO_TARGET_TMPDIR")).join("jdesk-to-install");
        let strip = Command::new("strip")
            .arg("-o")
            .args([small.as_path(), Path::new(env!("CARGO_BIN_EXE_jdesk"))])
            .status();
        assert!(strip.unwrap().success());
        small
    })
}

/// A port that no other test gets. Linux gives a program that asks for any port one from 32768 up, so a lower one is
/// still free when the helper starts.
fn free_port() -> u16 {
    static TAKEN: AtomicU32 = AtomicU32::new(0);
    const FIRST: u32 = 20_000;
    const COUNT: u32 = 12_000;
    // Another run of these tests at the same time starts elsewhere.
    let start = std::process::id() * 100;
    loop {
        let place = (start + TAKEN.fetch_add(1, Ordering::Relaxed)) % COUNT;
        let port = u16::try_from(FIRST + place).unwrap();
        if TcpListener::bind(("127.0.0.1", port)).is_ok() {
            return port;
        }
    }
}

struct Computer {
    root: tempfile::TempDir,
}

impl Computer {
    fn new() -> Computer {
        let computer = Computer {
            root: tempfile::tempdir().unwrap(),
        };
        for folder in ["home", "runtime", "commands", "drive_d"] {
            fs::create_dir_all(computer.path(folder)).unwrap();
        }
        fs::create_dir_all(computer.path("drive_c/Users/Some One")).unwrap();
        // The daily ports are fixed, and these tests run side by side.
        for name in ["port", "artefact_port"] {
            fs::write(computer.path(name), free_port().to_string()).unwrap();
        }
        computer.build_interface("first build");
        computer.build_adapters("1.0.0");
        for (name, body) in [
            ("systemctl", SYSTEMCTL),
            ("loginctl", LOGINCTL),
            ("wslpath", WSLPATH),
            ("powershell.exe", POWERSHELL),
        ] {
            let record = r#"printf '%s\n' "${0##*/} $*" >> "$ROOT/calls""#;
            write_program(
                &computer.path("commands").join(name),
                format!("#!/bin/sh\n{record}\n{body}"),
            );
        }
        computer
    }

    fn path(&self, relative: &str) -> PathBuf {
        self.root.path().join(relative)
    }

    fn text(&self, relative: &str) -> String {
        fs::read_to_string(self.path(relative)).unwrap_or_default()
    }

    /// Stands in for `pnpm build`.
    fn build_interface(&self, page: &str) {
        fs::create_dir_all(self.path("build/_app")).unwrap();
        fs::write(self.path("build/index.html"), page).unwrap();
        fs::write(self.path("build/_app/start.js"), "start()").unwrap();
    }

    /// Stands in for `pnpm build:adapters`.
    fn build_adapters(&self, version: &str) {
        let package = self
            .path("adapters/node_modules")
            .join("@agentclientprotocol/claude-agent-acp");
        fs::create_dir_all(package.join("dist")).unwrap();
        fs::write(package.join("dist/index.js"), "").unwrap();
        let manifest = json!({ "version": version }).to_string();
        fs::write(package.join("package.json"), manifest).unwrap();
    }

    /// The version of the Claude adapter in one of the installed folders.
    fn adapter_version(&self, folder: &str) -> Value {
        let package = "node_modules/@agentclientprotocol/claude-agent-acp/package.json";
        let text = self.text(&format!("home/.local/lib/jdesk/{folder}/{package}"));
        let manifest: Value = serde_json::from_str(&text).unwrap();
        manifest["version"].clone()
    }

    fn try_install(&self, arguments: &[&str]) -> Output {
        let interface = self.path("build");
        let adapters = self.path("adapters");
        let mut all = vec!["install", "--interface", interface.to_str().unwrap()];
        all.extend(["--adapters", adapters.to_str().unwrap()]);
        all.extend(arguments);
        self.jdesk(&all)
    }

    fn jdesk(&self, arguments: &[&str]) -> Output {
        self.command(arguments).output().unwrap()
    }

    fn command(&self, arguments: &[&str]) -> Command {
        let mut command = Command::new(program());
        command
            .args(arguments)
            .env_clear()
            .env("ROOT", self.root.path())
            .env("HOME", self.path("home"))
            .env("XDG_RUNTIME_DIR", self.path("runtime"))
            .env("PATH", self.path("commands"))
            .env("USER", "someone")
            .env("WSL_DISTRO_NAME", "Some-Distro");
        command
    }

    fn status(&self) -> String {
        let mut command = Command::new(program());
        command.arg("status").env_clear();
        command.env("HOME", self.path("home"));
        command
            .env("JDESK_INSTANCE", "daily")
            .env("PATH", self.path("commands"));
        let output = command.output().unwrap();
        String::from_utf8_lossy(&output.stdout).into_owned()
    }

    /// The names of the copies of the database that an install has made.
    fn update_copies(&self) -> Vec<String> {
        let Ok(entries) = fs::read_dir(self.path(DATA).join("backups/before-change")) else {
            return Vec::new();
        };
        let names = entries.map(|entry| entry.unwrap().file_name().into_string().unwrap());
        names.filter(|name| name.contains("update")).collect()
    }

    fn install(&self) {
        let output = self.try_install(&["--backup", r"D:\jdesk backup"]);
        assert!(output.status.success(), "{}", error_text(&output));
    }

    /// Every file under the home and Windows folders except the helper's data, with its content.
    fn snapshot(&self) -> Vec<(PathBuf, Vec<u8>)> {
        let mut files = Vec::new();
        let mut folders = vec![self.path("home"), self.path("drive_c")];
        while let Some(folder) = folders.pop() {
            for entry in fs::read_dir(folder).unwrap() {
                let path = entry.unwrap().path();
                if path == self.path(DATA) {
                    continue;
                }
                if path.is_dir() {
                    folders.push(path);
                } else {
                    files.push((path.clone(), fs::read(&path).unwrap()));
                }
            }
        }
        files.sort();
        files
    }
}

impl Drop for Computer {
    /// Stops the helper and every `jdesk hold`, and waits until they are gone.
    fn drop(&mut self) {
        let processes = self.text("helper.pid") + &self.text("hold.pids");
        for process in processes.lines() {
            let _ = Command::new("kill").arg(process).output();
            let deadline = Instant::now() + Duration::from_secs(10);
            while Path::new("/proc").join(process).exists() && Instant::now() < deadline {
                thread::sleep(Duration::from_millis(20));
            }
        }
    }
}

/// Replaces the file instead of writing into it, because Linux refuses a write to a program that is running.
fn write_program(path: &Path, text: impl AsRef<[u8]>) {
    let _ = fs::remove_file(path);
    fs::write(path, text).unwrap();
    fs::set_permissions(path, fs::Permissions::from_mode(0o755)).unwrap();
}

fn printed(output: &Output) -> String {
    String::from_utf8_lossy(&output.stdout).into_owned()
}

fn error_text(output: &Output) -> String {
    String::from_utf8_lossy(&output.stderr).into_owned()
}

const WSL_CONFIG: &str = "drive_c/Users/Some One/.wslconfig";
const PROGRAM: &str = "home/.local/bin/jdesk";
const PREVIOUS: &str = "home/.local/bin/jdesk.previous";
const DATA: &str = "home/.local/share/jdesk";
const INTERFACE: &str = "home/.local/lib/jdesk/interface";
const PREVIOUS_INTERFACE: &str = "home/.local/lib/jdesk/interface.previous";

#[test]
fn an_install_with_a_backup_folder_works_and_uninstall_reverses_it() {
    let computer = Computer::new();
    fs::write(computer.path(WSL_CONFIG), "[wsl2]\r\nmemory=8GB").unwrap();
    let before = computer.snapshot();

    computer.install();

    assert_eq!(computer.text(WSL_CONFIG), "[wsl2]\r\nmemory=8GB");
    assert!(computer.path("linger").exists());
    assert!(
        computer
            .path("home/.config/systemd/user/jdesk.service")
            .exists()
    );
    assert!(!computer.path(PREVIOUS).exists());
    assert_eq!(
        computer.text(&format!("{INTERFACE}/index.html")),
        "first build"
    );
    assert_eq!(
        computer.text(&format!("{INTERFACE}/_app/start.js")),
        "start()"
    );
    assert!(!computer.path(PREVIOUS_INTERFACE).exists());
    let log = computer.text(&format!("{DATA}/logs/helper.log"));
    assert!(!log.contains("no built interface"), "the log: {log}");
    let found = "found @agentclientprotocol/claude-agent-acp 1.0.0";
    assert!(log.contains(found), "the log: {log}");
    // The settings page can change the folder later, so no variable sets it.
    assert!(!computer.path("home/.config/jdesk/service.env").exists());
    let backup_folder = computer.path("drive_d/jdesk backup");
    assert!(
        computer
            .status()
            .contains(&format!("Backup folder  {}\n", backup_folder.display()))
    );
    let session = computer.text("runtime/jdesk/windows.env");
    // No session is held, so none is named.
    assert!(!session.contains("WSL_INTEROP"));
    assert!(session.contains("PATH="));
    assert!(session.contains("WSL_DISTRO_NAME=\"Some-Distro\"\n"));
    let calls = computer.text("calls");
    assert!(calls.contains(r"create-backup-folder.ps1 -Folder D:\jdesk backup"));
    assert!(!calls.contains("register-"));

    let output = computer.jdesk(&["uninstall"]);
    assert!(output.status.success(), "{}", error_text(&output));

    let calls = computer.text("calls");
    assert!(calls.contains("remove-start-task.ps1 -TaskName jdesk helper"));
    assert!(calls.contains("remove-alerts.ps1"));
    assert!(calls.contains("remove-task-files.ps1"));
    assert!(calls.contains("systemctl --user stop jdesk.service"));
    assert!(!computer.path("linger").exists());
    assert!(!computer.path("runtime/jdesk/windows.env").exists());
    assert!(computer.path(DATA).join("jdesk.sqlite").exists());
    assert_eq!(computer.snapshot(), before);
}

#[test]
fn an_install_with_no_backup_folder_leaves_windows_alone() {
    let computer = Computer::new();
    let output = computer.try_install(&[]);
    assert!(output.status.success(), "{}", error_text(&output));
    assert!(!computer.text("calls").contains("powershell.exe"));
    let windows = |files: Vec<(PathBuf, Vec<u8>)>| {
        let is_there = |path: &PathBuf| path.starts_with(computer.path("drive_c"));
        files.into_iter().filter(|(path, _)| is_there(path)).count()
    };
    assert_eq!(windows(computer.snapshot()), 0);

    assert!(computer.jdesk(&["uninstall"]).status.success());
    assert_eq!(computer.snapshot(), Vec::new());
}

#[test]
fn the_background_goes_on_and_off_while_the_helper_runs() {
    let computer = Computer::new();
    computer.install();
    let helper = computer.text("helper.pid");
    let session = || computer.text("runtime/jdesk/windows.env");

    let output = computer.jdesk(&["background", "on"]);
    assert!(output.status.success(), "{}", error_text(&output));
    let start = "-TaskName jdesk helper -Distribution Some-Distro -Program";
    assert!(computer.text("calls").contains(start));
    assert!(session().contains("WSL_INTEROP="));

    // An update leaves it on.
    computer.install();
    assert!(session().contains("WSL_INTEROP="));
    assert_eq!(computer.text("calls").matches(start).count(), 2);

    let output = computer.jdesk(&["background", "off"]);
    assert!(output.status.success(), "{}", error_text(&output));
    assert!(!computer.path("task").exists());
    assert!(!session().contains("WSL_INTEROP="));
    assert!(session().contains("PATH="));
    assert!(computer.path("linger").exists());
    let still = computer.text("helper.pid");
    assert_ne!(still, helper, "the update started it again");
    assert!(Path::new("/proc").join(still.trim()).exists());

    computer.install();
    assert_eq!(computer.text("calls").matches(start).count(), 2);
}

#[test]
fn a_background_that_fails_says_what_the_task_said() {
    let computer = Computer::new();
    computer.install();
    let log = "2027-01-31 09:30:00 starting Some-Distro\nNo such distro.\n2027-01-31 09:30:01 Some-Distro stopped with exit code -1\n";
    fs::write(computer.path("task_error"), log).unwrap();
    let output = computer.jdesk(&["background", "on"]);
    assert!(output.status.success(), "{}", error_text(&output));
    assert!(printed(&output).contains("yet: No such distro.\n"));

    assert!(computer.jdesk(&["uninstall"]).status.success());
    assert!(!computer.path("task").exists());
}

/// Makes the install look like one of a version that always set up the task and turned off WSL's idle shutdown.
fn make_older(computer: &Computer, before: &str, edited: &str) {
    let config = computer.path(WSL_CONFIG);
    let copy = computer.path(&format!("{WSL_CONFIG}.before-jdesk"));
    fs::write(&copy, before).unwrap();
    fs::write(&config, edited).unwrap();
    assert!(computer.jdesk(&["background", "on"]).status.success());

    let file = computer.path("home/.local/lib/jdesk/install.json");
    let mut record: Value = serde_json::from_str(&fs::read_to_string(&file).unwrap()).unwrap();
    let fields = record.as_object_mut().unwrap();
    fields.remove("in_background");
    fields.remove("distribution");
    let change = json!({ "inserted": "vmIdleTimeout=-1\n", "replaced": "" });
    let edit = json!({ "file": config, "copy": copy, "change": change });
    fields.insert("wsl_config".to_string(), edit);
    fs::write(&file, record.to_string()).unwrap();
}

#[test]
fn an_update_from_an_older_install_gives_the_wsl_setting_back_and_keeps_the_task() {
    let computer = Computer::new();
    computer.install();
    let edited = "[wsl2]\nvmIdleTimeout=-1\nmemory=12GB\n";
    make_older(&computer, "[wsl2]\nmemory=8GB\n", edited);

    computer.install();
    // Another line has changed since, so that stays, and so does the copy from before.
    assert_eq!(computer.text(WSL_CONFIG), "[wsl2]\nmemory=12GB\n");
    let copy = format!("{WSL_CONFIG}.before-jdesk");
    assert_eq!(computer.text(&copy), "[wsl2]\nmemory=8GB\n");
    assert!(computer.path("task").exists());
    assert!(computer.path("linger").exists());
    assert!(!computer.text("calls").contains("alerts.ps1"));
}

#[test]
fn uninstall_reverses_an_older_install() {
    let computer = Computer::new();
    let before = "[wsl2]\nmemory=8GB\n";
    fs::write(computer.path(WSL_CONFIG), before).unwrap();
    let files = computer.snapshot();
    computer.install();
    make_older(&computer, before, "[wsl2]\nvmIdleTimeout=-1\nmemory=8GB\n");

    let output = computer.jdesk(&["uninstall"]);
    assert!(output.status.success(), "{}", error_text(&output));
    assert!(!computer.path("task").exists());
    assert!(!computer.path("linger").exists());
    assert_eq!(computer.snapshot(), files);
}

#[test]
fn a_refused_linger_is_a_warning_unless_the_users_systemd_needs_it() {
    let computer = Computer::new();
    fs::write(computer.path("refuse_linger"), "").unwrap();
    let output = computer.try_install(&[]);
    assert!(output.status.success(), "{}", error_text(&output));
    assert!(printed(&output).contains("Warning: linger is off"));

    fs::write(computer.path("no_systemd"), "").unwrap();
    let output = computer.try_install(&[]);
    assert!(!output.status.success());
    assert!(error_text(&output).contains("wsl --shutdown"));

    // Linger starts the user's systemd.
    fs::remove_file(computer.path("refuse_linger")).unwrap();
    let output = computer.try_install(&[]);
    assert!(output.status.success(), "{}", error_text(&output));
}

#[test]
fn open_starts_a_helper_that_does_not_run() {
    let computer = Computer::new();
    computer.install();
    let stop = "systemctl --user stop jdesk.service";
    let stopped = Command::new("/bin/sh")
        .args(["-c", stop])
        .env("ROOT", computer.root.path())
        .env("PATH", computer.path("commands"))
        .status();
    assert!(stopped.unwrap().success());
    fs::remove_file(computer.path("runtime/jdesk/windows.env")).unwrap();

    let output = computer
        .command(&["open"])
        .env("JDESK_INSTANCE", "daily")
        .output()
        .unwrap();
    assert!(output.status.success(), "{}", error_text(&output));
    let port = computer.text("port");
    let start = format!("http://127.0.0.1:{port}/start?token=");
    assert!(printed(&output).starts_with(&start));
    assert!(computer.text("runtime/jdesk/windows.env").contains("PATH="));
}

#[test]
fn uninstall_leaves_linger_on_while_it_would_stop_something_else() {
    let computer = Computer::new();
    let unit = "music.service loaded active running A player\n";
    fs::write(computer.path("units"), unit).unwrap();
    computer.install();
    let output = computer.jdesk(&["uninstall"]);
    assert!(output.status.success(), "{}", error_text(&output));
    assert!(computer.path("linger").exists());
    assert!(String::from_utf8_lossy(&output.stdout).contains("would stop: music.service\n"));

    // A session keeps the user's systemd up.
    fs::remove_file(computer.path("linger")).unwrap();
    fs::write(computer.path("sessions"), "c1\n").unwrap();
    computer.install();
    assert!(computer.jdesk(&["uninstall"]).status.success());
    assert!(!computer.path("linger").exists());
}

#[test]
fn a_second_install_keeps_the_previous_copy_and_what_the_first_one_recorded() {
    let computer = Computer::new();
    computer.install();
    // Bytes added to the end of a program don't change what it does, and tell the two copies apart.
    let mut old_program = fs::read(computer.path(PROGRAM)).unwrap();
    old_program.extend(b"old");
    write_program(&computer.path(PROGRAM), &old_program);
    computer.build_interface("second build");
    computer.build_adapters("1.1.0");
    fs::remove_file(computer.path("build/_app/start.js")).unwrap();

    computer.install();

    assert_eq!(
        computer.text(&format!("{INTERFACE}/index.html")),
        "second build"
    );
    assert!(!computer.path(INTERFACE).join("_app/start.js").exists());
    assert_eq!(
        computer.text(&format!("{PREVIOUS_INTERFACE}/index.html")),
        "first build"
    );
    assert_eq!(computer.adapter_version("adapters"), "1.1.0");
    assert_eq!(computer.adapter_version("adapters.previous"), "1.0.0");

    assert!(fs::read(computer.path(PREVIOUS)).unwrap() == old_program);
    assert!(fs::read(computer.path(PROGRAM)).unwrap() != old_program);

    assert!(computer.jdesk(&["uninstall"]).status.success());
    assert!(!computer.path("linger").exists());
    assert!(!computer.path(WSL_CONFIG).exists());
}

#[test]
fn an_update_deletes_the_copies_of_the_agents_once_the_new_helper_runs() {
    let computer = Computer::new();
    let engine = "node_modules/@openai/codex-linux-x64";
    fs::create_dir_all(computer.path("adapters").join(engine)).unwrap();
    computer.install();
    fs::remove_dir_all(computer.path("adapters")).unwrap();
    computer.build_adapters("1.1.0");
    let previous = computer.path("home/.local/lib/jdesk/adapters.previous");

    // The way back needs them until then.
    let database = computer.path(DATA).join("jdesk.sqlite");
    fs::rename(&database, computer.path("kept.sqlite")).unwrap();
    fs::create_dir(&database).unwrap();
    assert!(!computer.try_install(&["--wait", "1"]).status.success());
    assert!(previous.join(engine).exists());

    fs::remove_dir(&database).unwrap();
    fs::rename(computer.path("kept.sqlite"), &database).unwrap();
    computer.install();
    assert!(!previous.exists());
    assert_eq!(computer.adapter_version("adapters"), "1.1.0");
}

#[test]
fn the_folder_of_an_older_install_moves_from_the_variable_to_the_settings() {
    let computer = Computer::new();
    let settings = "home/.config/jdesk/service.env";
    fs::create_dir_all(computer.path("home/.config/jdesk")).unwrap();
    let older = "MINE=1\nJDESK_BACKUP=\"/an/older/folder\"\n";
    fs::write(computer.path(settings), older).unwrap();
    computer.install();
    assert_eq!(computer.text(settings), "MINE=1\n");

    // The previous program needs the line when the new one doesn't start.
    fs::write(computer.path(settings), older).unwrap();
    let database = computer.path(DATA).join("jdesk.sqlite");
    fs::rename(&database, computer.path("kept.sqlite")).unwrap();
    fs::create_dir(&database).unwrap();
    let output = computer.try_install(&["--backup", r"D:\jdesk backup", "--wait", "1"]);
    assert!(!output.status.success());
    assert_eq!(computer.text(settings), older);
}

#[test]
fn a_failed_start_prints_the_way_back_and_a_retry_keeps_it() {
    let computer = Computer::new();
    computer.install();
    let working_program = fs::read(computer.path(PROGRAM)).unwrap();
    // A helper can't start on a database from a newer version. A folder in its place fails in the same way.
    let database = computer.path(DATA).join("jdesk.sqlite");
    let kept = computer.path("kept.sqlite");
    fs::rename(&database, &kept).unwrap();
    fs::create_dir(&database).unwrap();

    for build in ["second build", "third build"] {
        computer.build_interface(build);
        let output = computer.try_install(&["--wait", "1"]);
        assert!(!output.status.success());
        let way_back = format!(
            "mv '{}' '{}' && rm -r '{interface}' && mv '{}' '{interface}' && rm -r '{adapters}' && mv '{adapters}.previous' '{adapters}' && systemctl --user restart jdesk.service",
            computer.path(PREVIOUS).display(),
            computer.path(PROGRAM).display(),
            computer.path(PREVIOUS_INTERFACE).display(),
            interface = computer.path(INTERFACE).display(),
            adapters = computer.path("home/.local/lib/jdesk/adapters").display()
        );
        assert!(error_text(&output).contains(&way_back));
        // Stands in for a broken build, which a retry must not keep as the way back.
        write_program(&computer.path(PROGRAM), "broken");
    }

    assert!(fs::read(computer.path(PREVIOUS)).unwrap() == working_program);
    let previous_page = format!("{PREVIOUS_INTERFACE}/index.html");
    assert_eq!(computer.text(&previous_page), "first build");
}

#[test]
fn an_update_copies_the_database_first_and_a_retry_leaves_that_copy() {
    let computer = Computer::new();
    computer.install();
    assert_eq!(computer.update_copies(), Vec::<String>::new());
    computer.install();
    assert_eq!(computer.update_copies(), ["000001-update.sqlite"]);

    // The helper refuses a database from a newer version.
    let database = rusqlite::Connection::open(computer.path(DATA).join("jdesk.sqlite")).unwrap();
    database.pragma_update(None, "user_version", 999).unwrap();
    drop(database);
    for _ in 0..3 {
        assert!(!computer.try_install(&["--wait", "1"]).status.success());
    }
    let mut copies = computer.update_copies();
    copies.sort();
    assert_eq!(copies, ["000001-update.sqlite", "000002-update.sqlite"]);
}

#[test]
fn a_program_that_never_started_is_not_kept_as_the_way_back() {
    let computer = Computer::new();
    // A folder in the database's place stops the helper from starting.
    fs::create_dir_all(computer.path(DATA).join("jdesk.sqlite")).unwrap();

    for _ in 0..2 {
        let output = computer.try_install(&["--wait", "1"]);
        assert!(!output.status.success());
        assert!(error_text(&output).contains("no previous program"));
        assert!(!computer.path(PREVIOUS).exists());
        assert!(!computer.path(PREVIOUS_INTERFACE).exists());
    }
}

#[test]
fn make_passes_the_backup_folder_on_as_it_was_typed() {
    let computer = Computer::new();
    // One line for each argument.
    let print_arguments = r#"printf '%s\n' "$@" > "$ROOT/arguments""#;
    for name in ["pnpm", "cargo"] {
        write_program(
            &computer.path("commands").join(name),
            format!("#!/bin/sh\n{print_arguments}"),
        );
    }
    let install = |settings: &[&str]| {
        let output = Command::new("/usr/bin/make")
            .current_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/../.."))
            .arg("install")
            .args(settings)
            .env_clear()
            .env("ROOT", computer.root.path())
            .env("HOME", computer.path("home"))
            .env("PATH", computer.path("commands"))
            .output()
            .unwrap();
        assert!(output.status.success(), "{}", error_text(&output));
        computer.text("arguments")
    };

    for folder in [r"X:\a$b $(HOME) $$ `c`", r"X:\jdesk backup"] {
        let arguments = install(&[&format!("BACKUP={folder}")]);
        assert!(
            arguments.ends_with(&format!("--backup\n{folder}\n")),
            "{arguments}"
        );
    }
    assert!(!install(&[]).contains("--backup"));
}

#[test]
fn a_refused_backup_folder_changes_nothing() {
    let computer = Computer::new();
    fs::create_dir(computer.path("drive_d/photos")).unwrap();
    fs::write(computer.path("drive_d/photos/one.jpg"), "").unwrap();
    // Another program's databases.
    fs::create_dir(computer.path("drive_d/albums")).unwrap();
    fs::write(computer.path("drive_d/albums/albums.sqlite"), "").unwrap();
    // A folder with the name of jdesk's own, and something else in it.
    fs::create_dir_all(computer.path("drive_d/site/content/pages")).unwrap();

    for folder in [r"D:\", r"D:\photos", r"D:\albums", r"D:\site"] {
        let output = computer.try_install(&["--backup", folder]);
        assert!(!output.status.success());
        assert!(error_text(&output).contains("can't be the backup folder"));
    }

    assert_eq!(computer.snapshot(), Vec::new());
    assert!(!computer.text("calls").contains("powershell.exe"));
}

/// Answers `jdesk status` as a helper does whose one chat is in this state.
fn answer_status(computer: &Computer, is_working: bool) {
    let data = computer.path("home/.local/share/jdesk");
    let ask = |text: &str| {
        let mut stream = UnixStream::connect(data.join("helper.sock")).unwrap();
        stream.write_all(text.as_bytes()).unwrap();
        let mut reply = String::new();
        BufReader::new(stream).read_line(&mut reply).unwrap();
        reply
    };
    let mut status: Value = serde_json::from_str(&ask("\"Status\"\n")).unwrap();
    status["Done"]["chats"] = json!([{ "id": "one", "folder": "/work", "is_working": is_working }]);

    fs::remove_file(data.join("helper.sock")).unwrap();
    let listener = UnixListener::bind(data.join("helper.sock")).unwrap();
    thread::spawn(move || {
        let (mut stream, _) = listener.accept().unwrap();
        BufReader::new(&stream)
            .read_line(&mut String::new())
            .unwrap();
        writeln!(stream, "{status}").unwrap();
    });
}

#[test]
fn an_install_waits_for_the_chats_that_work() {
    let computer = Computer::new();
    computer.install();
    computer.build_interface("second build");
    let page = ".local/lib/jdesk/interface/index.html";

    answer_status(&computer, true);
    let calls = computer.text("calls");
    let refused = computer.try_install(&[]);
    assert!(!refused.status.success());
    assert!(error_text(&refused).contains("the chats that are working, 1 in all"));
    assert_eq!(computer.text(&format!("home/{page}")), "first build");
    assert_eq!(computer.text("calls"), calls);
}

#[test]
fn a_folder_with_daily_copies_is_accepted() {
    let computer = Computer::new();
    fs::create_dir(computer.path("drive_d/jdesk backup")).unwrap();
    fs::write(computer.path("drive_d/jdesk backup/2026-12-30.sqlite"), "").unwrap();
    fs::create_dir_all(computer.path("drive_d/jdesk backup/content/0a/ff")).unwrap();
    computer.install();
}

#[test]
fn warns_only_when_the_backup_folder_is_known_to_share_the_disk_of_wsl() {
    let computer = Computer::new();
    let warns = || {
        let output = computer.try_install(&["--backup", r"D:\jdesk backup"]);
        assert!(output.status.success(), "{}", error_text(&output));
        String::from_utf8_lossy(&output.stdout).contains("same physical disk")
    };

    assert!(!warns(), "Windows could not tell");
    fs::write(computer.path("disks"), "different\n").unwrap();
    assert!(!warns());
    fs::write(computer.path("disks"), "same\n").unwrap();
    assert!(warns());
    let question = r"compare-disks.ps1 -Distribution Some-Distro -Folder D:\jdesk backup";
    assert!(computer.text("calls").contains(question));
}

#[test]
fn an_install_with_no_built_interface_changes_nothing() {
    let computer = Computer::new();
    fs::remove_file(computer.path("build/index.html")).unwrap();

    let output = computer.try_install(&[]);
    assert!(!output.status.success());
    assert!(error_text(&output).contains("no built interface"));
    assert_eq!(computer.snapshot(), Vec::new());
}

#[test]
fn a_distro_whose_name_needs_quotes_gets_no_task() {
    let computer = Computer::new();
    computer.install();
    let output = computer
        .command(&["background", "on"])
        .env("WSL_DISTRO_NAME", "Some & Distro")
        .output()
        .unwrap();
    assert!(!output.status.success());
    assert!(error_text(&output).contains("WSL_DISTRO_NAME is \"Some & Distro\""));
    assert!(!computer.text("calls").contains("register-start-task.ps1"));
}

#[test]
fn a_background_that_stops_half_way_can_be_undone() {
    let computer = Computer::new();
    fs::write(computer.path("refuse_task"), "").unwrap();
    computer.install();
    let output = computer.jdesk(&["background", "on"]);
    assert!(!output.status.success());
    assert!(error_text(&output).contains("Access is denied."));

    assert!(computer.jdesk(&["uninstall"]).status.success());
    assert_eq!(computer.snapshot(), Vec::new());
    assert!(!computer.path("linger").exists());
}

#[test]
fn uninstall_with_nothing_installed_says_so() {
    let computer = Computer::new();
    let output = computer.jdesk(&["uninstall"]);
    assert!(!output.status.success());
    assert!(error_text(&output).contains("nothing to undo"));
}
