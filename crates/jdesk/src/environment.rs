//! The environment of the user's interactive login shell.
//!
//! A service doesn't get a terminal's `PATH`, and the agents are installed where only that `PATH` finds them.
//! So the helper asks the login shell for its environment and starts the agents with it.

use std::collections::HashMap;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::time::Duration;

use tokio::process::Command;

use crate::clock;
use crate::environment_file;
use crate::error::HelperError;
use crate::hold;
use crate::private_file;

/// Where WSL shows the drives of Windows.
const WINDOWS_DRIVES: &str = "/mnt";

/// The variables of a login shell. It can hold secrets, so it is never logged.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Environment {
    variables: HashMap<String, String>,
}

/// Where an `Environment` came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Source {
    /// Read from the shell just now.
    Shell,
    /// The shell failed or took too long, so the last good one was read from its file.
    LastGood,
    /// The shell failed and there is no last good one. This is the helper's own environment.
    Own,
}

impl Environment {
    #[cfg(test)]
    pub fn with_path(folder: &Path) -> Environment {
        let path = ("PATH".to_string(), folder.display().to_string());
        Environment {
            variables: HashMap::from([path]),
        }
    }

    /// The variables of this program itself.
    pub fn own() -> Environment {
        Environment {
            variables: std::env::vars().collect(),
        }
    }

    /// The full path of a program, found the way a shell finds it on `PATH`.
    pub fn find_program(&self, name: &str) -> Option<PathBuf> {
        let path = self.variables.get("PATH")?;
        path.split(':')
            .filter(|folder| !folder.is_empty())
            .map(|folder| Path::new(folder).join(name))
            .find(|candidate| is_program(candidate))
    }

    pub fn variables(&self) -> &HashMap<String, String> {
        &self.variables
    }

    /// The full path of an agent's program. It is that of the link when the program is one, because an update of the
    /// agent replaces what the link leads to.
    ///
    /// The installers of the agents use `~/.local/bin`, which some shells put on `PATH` only when it was there at
    /// their start. A program on a Windows drive runs in Windows, so it does not count.
    pub fn find_agent(&self, name: &str) -> Option<PathBuf> {
        let path = self.variables.get("PATH").map_or("", String::as_str);
        let home_programs = self.home().map(|home| home.join(".local/bin"));
        path.split(':')
            .filter(|folder| !folder.is_empty())
            .map(PathBuf::from)
            .chain(home_programs)
            .filter(|folder| !folder.starts_with(WINDOWS_DRIVES))
            .map(|folder| folder.join(name))
            .find(|candidate| is_program(candidate) && !leads_to_windows(candidate))
    }

    pub fn home(&self) -> Option<PathBuf> {
        self.variables.get("HOME").map(PathBuf::from)
    }

    /// The path with a leading `~` replaced by the home folder.
    pub fn expand_home(&self, path: &str) -> PathBuf {
        let rest = match path.strip_prefix('~') {
            Some("") => "",
            Some(rest) if rest.starts_with('/') => rest.trim_start_matches('/'),
            _ => return PathBuf::from(path),
        };
        match self.home() {
            Some(home) => home.join(rest),
            None => PathBuf::from(path),
        }
    }

    /// The variables to start an agent with: these, with those of the WSL session that is open now.
    ///
    /// `session_file` is the file `jdesk hold` writes. A new session replaces it while the helper runs, and a
    /// Windows program can only be started through a session that is open. So it is read at each call.
    /// The session's folders go at the end of `PATH`, for a helper that started before there was a session.
    pub fn for_agent(&self, session_file: &Path) -> HashMap<String, String> {
        let mut variables = self.variables.clone();
        // The helper's own settings would point a `jdesk` that an agent runs at this helper's data.
        variables.retain(|name, _| !name.starts_with("JDESK_"));
        let Ok(text) = fs::read_to_string(session_file) else {
            return variables;
        };
        // One from the start of the helper can name a session that has closed.
        variables.remove(hold::SESSION);
        let mut session = environment_file::variables(&text);
        let own_path = variables.get("PATH").cloned().unwrap_or_default();
        let session_path = session.remove("PATH").unwrap_or_default();
        variables.extend(session);
        variables.insert("PATH".to_string(), join_paths(&own_path, &session_path));
        variables
    }
}

/// The folders of both, in order and each once.
fn join_paths(first: &str, second: &str) -> String {
    let mut folders = Vec::new();
    for folder in first.split(':').chain(second.split(':')) {
        if !folder.is_empty() && !folders.contains(&folder) {
            folders.push(folder);
        }
    }
    folders.join(":")
}

fn leads_to_windows(program: &Path) -> bool {
    program
        .canonicalize()
        .is_ok_and(|target| target.starts_with(WINDOWS_DRIVES))
}

fn is_program(path: &Path) -> bool {
    fs::metadata(path)
        .is_ok_and(|metadata| metadata.is_file() && metadata.permissions().mode() & 0o111 != 0)
}

/// Reads the login shell's environment, waiting at most `limit` for the shell.
/// The result is kept in `last_good_file`, which is the fallback when the shell fails next time.
pub async fn read(shell: &Path, limit: Duration, last_good_file: &Path) -> (Environment, Source) {
    if let Some(environment) = ask_shell(shell, limit).await {
        // The file is only a fallback, so a failure to write it is not worth stopping for.
        let _ = save(&environment, last_good_file);
        return (environment, Source::Shell);
    }
    if let Some(environment) = load(last_good_file) {
        return (environment, Source::LastGood);
    }
    (Environment::own(), Source::Own)
}

/// The `PATH` of the login shell. `None` when the shell does not answer.
pub async fn login_path(shell: &Path, limit: Duration) -> Option<String> {
    let mut environment = ask_shell(shell, limit).await?;
    environment.variables.remove("PATH")
}

async fn ask_shell(shell: &Path, limit: Duration) -> Option<Environment> {
    // A shell's start-up files can print anything, so the environment is read between two copies of a marker
    // that no start-up file could know.
    let marker = format!("jdesk-{}-{}", std::process::id(), clock::now_milliseconds());
    let script = format!("printf %s {marker}; env -0; printf %s {marker}");

    let shell_run = Command::new(shell)
        .arg("-ilc")
        .arg(script)
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .kill_on_drop(true)
        .output();
    let output = tokio::time::timeout(limit, shell_run).await.ok()?.ok()?;
    let variables = variables_between_markers(&output.stdout, marker.as_bytes())?;
    Some(Environment { variables })
}

/// Picks the `NAME=value` pairs out of `env -0` output that sits between two copies of `marker`.
/// `None` when a marker is missing, which means the shell did not finish.
fn variables_between_markers(output: &[u8], marker: &[u8]) -> Option<HashMap<String, String>> {
    let start = find(output, marker)? + marker.len();
    let end = start + find(&output[start..], marker)?;

    let mut variables = HashMap::new();
    for pair in output[start..end].split(|byte| *byte == 0) {
        // A pair that is not text, or has no name, can't be passed on and is left out.
        let Ok(pair) = std::str::from_utf8(pair) else {
            continue;
        };
        if let Some((name, value)) = pair.split_once('=').filter(|(name, _)| !name.is_empty()) {
            variables.insert(name.to_string(), value.to_string());
        }
    }
    Some(variables)
}

fn find(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    haystack
        .windows(needle.len())
        .position(|window| window == needle)
}

fn save(environment: &Environment, file: &Path) -> Result<(), HelperError> {
    let text = serde_json::to_string(&environment.variables)
        .map_err(|error| HelperError::io("write", file)(error.into()))?;
    // It can hold secrets.
    private_file::write(file, &text)
}

fn load(file: &Path) -> Option<Environment> {
    let text = fs::read_to_string(file).ok()?;
    let variables = serde_json::from_str(&text).ok()?;
    Some(Environment { variables })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fake_shell(directory: &Path, body: &str) -> PathBuf {
        let path = directory.join("fake-shell");
        fs::write(&path, format!("#!/bin/sh\n{body}\n")).unwrap();
        fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).unwrap();
        path
    }

    #[test]
    fn reads_only_what_is_between_the_markers() {
        let output = b"Welcome back!\nFOO=outside\0MARKPATH=/usr/bin:/bin\0NOTE=two\nlines\0EQUALS=a=b\0MARKbye\0LATER=1\0";
        let variables = variables_between_markers(output, b"MARK").unwrap();

        assert_eq!(variables.len(), 3);
        assert_eq!(variables["PATH"], "/usr/bin:/bin");
        assert_eq!(variables["NOTE"], "two\nlines");
        assert_eq!(variables["EQUALS"], "a=b");
    }

    #[test]
    fn a_missing_marker_gives_nothing() {
        assert_eq!(variables_between_markers(b"MARKPATH=/bin\0", b"MARK"), None);
        assert_eq!(variables_between_markers(b"PATH=/bin\0", b"MARK"), None);
    }

    #[test]
    fn finds_a_program_on_the_path_and_skips_a_file_that_can_not_run() {
        let directory = tempfile::tempdir().unwrap();
        let tools = directory.path().join("tools");
        let other = directory.path().join("other");
        fs::create_dir_all(&tools).unwrap();
        fs::create_dir_all(&other).unwrap();
        fs::write(other.join("agent"), "not a program").unwrap();
        let program = fake_shell(&tools, "exit 0");
        fs::rename(&program, tools.join("agent")).unwrap();

        let path = format!("{}:{}", other.display(), tools.display());
        let environment = Environment {
            variables: HashMap::from([("PATH".to_string(), path)]),
        };
        assert_eq!(environment.find_program("agent"), Some(tools.join("agent")));
        assert_eq!(environment.find_program("missing"), None);
    }

    #[test]
    fn finds_an_agent_by_its_link_and_in_the_home_folder_when_the_path_lacks_it() {
        let directory = tempfile::tempdir().unwrap();
        let home = directory.path().join("home");
        let programs = home.join(".local/bin");
        let versions = home.join("versions");
        let node_programs = home.join(".nvm/versions/node/v26.0.0/bin");
        for folder in [&programs, &versions, &node_programs] {
            fs::create_dir_all(folder).unwrap();
        }
        let link = programs.join("agent");
        let environment = |path: &str| Environment {
            variables: HashMap::from([
                ("PATH".to_string(), path.to_string()),
                ("HOME".to_string(), home.display().to_string()),
            ]),
        };
        let bare = environment("/usr/bin");
        assert_eq!(bare.find_agent("agent"), None);

        let installed = versions.join("1.0.0");
        fs::rename(fake_shell(directory.path(), "exit 0"), &installed).unwrap();
        std::os::unix::fs::symlink(&installed, &link).unwrap();
        assert_eq!(bare.find_agent("agent"), Some(link.clone()));

        let from_npm = node_programs.join("agent");
        fs::copy(&installed, &from_npm).unwrap();
        let with_npm = environment(&format!("/usr/bin:{}", node_programs.display()));
        assert_eq!(with_npm.find_agent("agent"), Some(from_npm));
    }

    #[test]
    fn a_program_on_a_windows_drive_is_not_an_agent() {
        let directory = tempfile::tempdir().unwrap();
        // A PC with no Windows drive has nothing to check.
        let program = Path::new("/mnt/c/Windows/System32/cmd.exe");
        if !is_program(program) {
            return;
        }
        let link = directory.path().join("cmd.exe");
        std::os::unix::fs::symlink(program, &link).unwrap();
        for folder in [program.parent().unwrap(), directory.path()] {
            let environment = Environment::with_path(folder);
            assert!(environment.find_program("cmd.exe").is_some());
            assert_eq!(environment.find_agent("cmd.exe"), None);
        }
    }

    #[test]
    fn only_a_leading_tilde_stands_for_the_home_folder() {
        let environment = Environment {
            variables: HashMap::from([("HOME".to_string(), "/home/someone".to_string())]),
        };
        for (path, expected) in [
            ("~", "/home/someone"),
            ("~/lists", "/home/someone/lists"),
            ("~//lists", "/home/someone/lists"),
            ("~other/lists", "~other/lists"),
            ("/work/~", "/work/~"),
        ] {
            assert_eq!(environment.expand_home(path), PathBuf::from(expected));
        }
    }

    #[test]
    fn an_agent_gets_the_session_that_is_open_when_it_starts() {
        let directory = tempfile::tempdir().unwrap();
        let session_file = directory.path().join("windows.env");
        let write_session = |socket: &str| {
            let text = environment_file::line("WSL_INTEROP", socket)
                + &environment_file::line("PATH", "/usr/bin:/mnt/c/Program Files/One");
            fs::write(&session_file, text).unwrap();
        };
        let environment = Environment {
            variables: HashMap::from([
                ("PATH".to_string(), "/home/tools:/usr/bin".to_string()),
                ("WSL_INTEROP".to_string(), "/run/WSL/old".to_string()),
                ("LANG".to_string(), "en_IE.UTF-8".to_string()),
                ("JDESK_INSTANCE".to_string(), "daily".to_string()),
            ]),
        };
        let without_session = environment.for_agent(&session_file);
        assert_eq!(without_session["WSL_INTEROP"], "/run/WSL/old");
        assert!(!without_session.contains_key("JDESK_INSTANCE"));

        for socket in ["/run/WSL/1_interop", "/run/WSL/2_interop"] {
            write_session(socket);
            let variables = environment.for_agent(&session_file);
            assert_eq!(variables["WSL_INTEROP"], socket);
            assert_eq!(variables["LANG"], "en_IE.UTF-8");
            assert_eq!(
                variables["PATH"],
                "/home/tools:/usr/bin:/mnt/c/Program Files/One"
            );
        }
    }

    #[tokio::test]
    async fn reads_the_shell_and_keeps_the_result_for_next_time() {
        let directory = tempfile::tempdir().unwrap();
        let last_good = directory.path().join("environment.json");
        // The real script is the third argument: the shell is run as `shell -ilc <script>`.
        let shell = fake_shell(
            directory.path(),
            "echo 'noise from a start-up file'; PATH=/from/shell:/usr/bin:/bin; export PATH; eval \"$2\"",
        );

        let (environment, source) = read(&shell, Duration::from_secs(10), &last_good).await;
        assert_eq!(source, Source::Shell);
        assert_eq!(environment.variables["PATH"], "/from/shell:/usr/bin:/bin");
        assert_eq!(
            fs::metadata(&last_good).unwrap().permissions().mode() & 0o777,
            0o600
        );

        let hangs = fake_shell(directory.path(), "sleep 30");
        let (again, source) = read(&hangs, Duration::from_millis(200), &last_good).await;
        assert_eq!(source, Source::LastGood);
        assert_eq!(again, environment);
    }

    #[tokio::test]
    async fn falls_back_to_its_own_environment_when_there_is_no_last_good_one() {
        let directory = tempfile::tempdir().unwrap();
        let fails = fake_shell(directory.path(), "exit 3");
        let (_, source) = read(
            &fails,
            Duration::from_secs(10),
            &directory.path().join("environment.json"),
        )
        .await;
        assert_eq!(source, Source::Own);
    }
}
