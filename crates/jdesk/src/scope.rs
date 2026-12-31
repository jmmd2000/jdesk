//! The systemd scope that holds one chat's agent and every process the agent starts.

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::time::Duration;

use futures_util::future::join_all;
use sha2::{Digest, Sha256};
use tokio::process::Command;
use tokio::time::timeout;

use crate::config::Instance;
use crate::error::HelperError;
use crate::random::hexadecimal;

/// The exit code of `systemctl stop` for a unit that does not exist.
const NO_SUCH_UNIT: i32 = 5;
/// How long `systemctl` may take. A scope's processes get 5 seconds of it to end by themselves.
const SYSTEMCTL_LIMIT: Duration = Duration::from_secs(10);

/// Names the scopes of one helper's chats, so that no helper ends those of another.
#[derive(Debug, Clone)]
pub struct Scopes {
    prefix: String,
}

impl Scopes {
    /// The name comes from the data folder, which only one helper can have, so a helper finds its own scopes after a
    /// restart.
    pub fn new(instance: Instance, data: &Path) -> Scopes {
        let instance = match instance {
            Instance::Daily => "daily",
            Instance::Dev => "dev",
            Instance::Test => "test",
        };
        // One folder can have more than one path.
        let folder = data.canonicalize().unwrap_or_else(|_| data.to_path_buf());
        let hash = Sha256::digest(folder.as_os_str().as_encoded_bytes());
        let prefix = format!("jdesk-{instance}-{}", hexadecimal(&hash[..6]));
        Scopes { prefix }
    }

    pub fn name(&self, chat_id: &str, process: u32) -> String {
        format!("{}-{chat_id}-{process}.scope", self.prefix)
    }

    /// Whether a process runs inside one of this helper's scopes. One that can't be read counts as outside.
    pub fn hold_process(&self, process_id: i32) -> bool {
        let start = format!("{}-", self.prefix);
        fs::read_to_string(format!("/proc/{process_id}/cgroup"))
            .is_ok_and(|cgroup| names_a_scope(&cgroup, &start))
    }

    /// Ends every scope of this helper, all at the same time. One that does not end leaves the others alone.
    pub async fn end_all(&self) -> Result<Ended, HelperError> {
        end_named(&format!("{}-", self.prefix)).await
    }

    /// Ends the scope of each process of one chat.
    pub async fn end_chat(&self, chat_id: &str) -> Result<Ended, HelperError> {
        end_named(&format!("{}-{chat_id}-", self.prefix)).await
    }
}

/// Ends every scope whose name starts with `start`.
async fn end_named(start: &str) -> Result<Ended, HelperError> {
    let pattern = format!("{start}*.scope");
    let list = [
        "list-units",
        "--all",
        "--plain",
        "--no-legend",
        "--full",
        &pattern,
    ];
    let text = systemctl(&list).await?.unwrap_or_default();
    let names = text
        .lines()
        .filter_map(|line| line.split(' ').next())
        .filter(|name| name.starts_with(start));
    let mut ended = Ended::default();
    for result in join_all(names.map(end)).await {
        match result {
            Ok(_) => ended.count += 1,
            Err(error) => ended.errors.push(error),
        }
    }
    Ok(ended)
}

/// What became of the scopes that were found.
#[derive(Debug, Default)]
pub struct Ended {
    pub count: usize,
    /// One for each scope that did not end.
    pub errors: Vec<HelperError>,
}

/// Ends the scope with every process in it. Returns once they are gone. Gives false when there was no such scope.
pub async fn end(name: &str) -> Result<bool, HelperError> {
    let stopped = systemctl(&["stop", name]).await?;
    Ok(stopped.is_some())
}

/// Runs `systemctl --user` and gives what it printed. `None` when it is about a unit that does not exist.
async fn systemctl(arguments: &[&str]) -> Result<Option<String>, HelperError> {
    let failed = |reason: String| HelperError::Command {
        command: format!("systemctl --user {}", arguments.join(" ")),
        reason,
    };
    let run = Command::new("systemctl")
        .arg("--user")
        .args(arguments)
        .stdin(Stdio::null())
        .kill_on_drop(true)
        .output();
    let output = timeout(SYSTEMCTL_LIMIT, run)
        .await
        .map_err(|_| failed("it took too long".to_string()))?
        .map_err(|error| failed(error.to_string()))?;
    if output.status.code() == Some(NO_SUCH_UNIT) {
        return Ok(None);
    }
    if !output.status.success() {
        let reason = String::from_utf8_lossy(&output.stderr).trim().to_string();
        return Err(failed(reason));
    }
    Ok(Some(String::from_utf8_lossy(&output.stdout).into_owned()))
}

/// Tells whether a chat's scope holds a process that is neither the agent nor one of its MCP servers.
///
/// The processes that come before the agent's first tool call are its own. A server may take seconds to start, so a
/// prompt can be under way by then. A process that comes later and is still there when no turn is open was left running
/// by a turn.
#[derive(Debug)]
pub struct ScopeWatch {
    /// The file that lists the processes of the scope.
    process_list: PathBuf,
    own: BTreeSet<i32>,
    has_used_tools: bool,
    last_look: Option<bool>,
    /// What was last told. A new turn may leave tool calls behind, so `false` is told again after each.
    told: Option<bool>,
}

impl ScopeWatch {
    /// Watches the scope that `process_id` is in.
    pub fn of_process(process_id: u32) -> Option<ScopeWatch> {
        let cgroup = fs::read_to_string(format!("/proc/{process_id}/cgroup")).ok()?;
        let path = cgroup.lines().find_map(|line| line.strip_prefix("0::/"))?;
        Some(ScopeWatch {
            process_list: Path::new("/sys/fs/cgroup").join(path).join("cgroup.procs"),
            own: BTreeSet::new(),
            has_used_tools: false,
            last_look: None,
            told: None,
        })
    }

    /// Call it with each tool call, as soon as the agent tells of it.
    pub fn note_tool_call(&mut self) {
        if !self.has_used_tools {
            self.own.extend(self.processes());
            self.has_used_tools = true;
        }
    }

    /// Call it when a turn is found open.
    pub fn note_turn(&mut self) {
        self.last_look = None;
        if self.told == Some(false) {
            self.told = None;
        }
    }

    /// Looks at a scope with no turn open. Gives whether it is busy when that is news.
    /// A finding counts once two looks agree, because a process may be about to end.
    pub fn look(&mut self) -> Option<bool> {
        if !self.has_used_tools {
            return None;
        }
        let is_busy = self.holds_others();
        let is_settled = self.last_look == Some(is_busy);
        self.last_look = Some(is_busy);
        if !is_settled || self.told == Some(is_busy) {
            return None;
        }
        self.told = Some(is_busy);
        Some(is_busy)
    }

    /// Whether the scope is busy at this moment. A yes counts as told.
    pub fn is_busy_now(&mut self) -> bool {
        let is_busy = self.has_used_tools && self.holds_others();
        if is_busy {
            self.told = Some(true);
        }
        is_busy
    }

    fn holds_others(&self) -> bool {
        let processes = self.processes();
        processes.iter().any(|process| !self.own.contains(process))
    }

    /// Empty for a scope that is gone.
    fn processes(&self) -> BTreeSet<i32> {
        let list = fs::read_to_string(&self.process_list).unwrap_or_default();
        list.lines().filter_map(|line| line.parse().ok()).collect()
    }
}

/// Whether a process runs inside a chat's scope. A process that can't be read counts as inside.
pub fn holds_process(process_id: i32) -> bool {
    match fs::read_to_string(format!("/proc/{process_id}/cgroup")) {
        Ok(cgroup) => names_a_scope(&cgroup, "jdesk-"),
        Err(_) => true,
    }
}

/// Looks for a scope whose name starts with `start` in the text of a process's `cgroup` file.
/// `Scopes::name` gives the name: `jdesk-<instance>-<hash of the data folder>-<chat>-<process number>.scope`.
fn names_a_scope(cgroup: &str, start: &str) -> bool {
    cgroup
        .lines()
        .flat_map(|line| line.split('/'))
        .any(|name| name.starts_with(start) && name.ends_with(".scope"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn names_a_chat_scope(cgroup: &str) -> bool {
        names_a_scope(cgroup, "jdesk-")
    }

    const USER: &str = "0::/user.slice/user-1000.slice/user@1000.service";

    #[test]
    fn finds_a_chat_scope_and_anything_nested_in_it() {
        let scopes = Scopes::new(Instance::Daily, Path::new("/data/jdesk"));
        let scope = scopes.name("4f0c2f9e-52a1-4d43-9d0b-0a1b2c3d4e5f", 2);
        assert!(names_a_chat_scope(&format!("{USER}/app.slice/{scope}\n")));
        assert!(names_a_chat_scope(&format!(
            "{USER}/app.slice/{scope}/inner\n"
        )));
        assert!(names_a_chat_scope(&format!(
            "1:name=systemd:/\n{USER}/{scope}\n"
        )));
    }

    #[test]
    fn a_terminal_and_the_helper_itself_are_outside() {
        for place in [
            "/init.scope",
            "/app.slice/jdesk.service",
            "/session-2.scope",
            "/app.slice/other-jdesk-daily.scope",
            "/app.slice/jdesk-notes.service",
        ] {
            assert!(!names_a_chat_scope(&format!("{USER}{place}\n")), "{place}");
        }
    }

    #[test]
    fn a_process_that_a_turn_left_behind_makes_the_scope_busy() {
        let directory = tempfile::tempdir().unwrap();
        let process_list = directory.path().join("cgroup.procs");
        let mut watch = ScopeWatch {
            process_list: process_list.clone(),
            own: BTreeSet::new(),
            has_used_tools: false,
            last_look: None,
            told: None,
        };
        let holds = |list: &str| fs::write(&process_list, list).unwrap();

        holds("10\n");
        assert_eq!(watch.look(), None);
        // A server that is slow to start, in a turn that has used no tool.
        holds("10\n11\n");
        watch.note_turn();
        assert_eq!([watch.look(), watch.look()], [None, None]);
        assert!(!watch.is_busy_now());
        watch.note_tool_call();
        assert_eq!(
            [watch.look(), watch.look(), watch.look()],
            [None, Some(false), None]
        );

        holds("10\n11\n12\n");
        watch.note_turn();
        watch.note_tool_call();
        assert_eq!(
            [watch.look(), watch.look(), watch.look()],
            [None, Some(true), None]
        );
        // Still busy after another turn, which is no news.
        watch.note_turn();
        assert_eq!([watch.look(), watch.look()], [None, None]);
        holds("10\n11\n");
        assert_eq!([watch.look(), watch.look()], [None, Some(false)]);

        // Before a sleep there is no time for a second look.
        assert!(!watch.is_busy_now());
        holds("10\n11\n13\n");
        assert!(watch.is_busy_now());
        assert_eq!([watch.look(), watch.look()], [None, None]);
        holds("10\n11\n");
        assert_eq!([watch.look(), watch.look()], [None, Some(false)]);
    }

    #[test]
    fn two_helpers_of_one_instance_have_scopes_of_their_own() {
        for instance in [Instance::Daily, Instance::Dev, Instance::Test] {
            let name = |data: &str| Scopes::new(instance, Path::new(data)).name("chat", 2);
            assert_eq!(name("/data/a/jdesk"), name("/data/a/jdesk"));
            assert_ne!(name("/data/a/jdesk"), name("/data/b/jdesk"));
            assert!(names_a_chat_scope(&format!(
                "0::/{}\n",
                name("/data/a/jdesk")
            )));
        }
    }

    #[test]
    fn a_process_that_is_gone_counts_as_inside() {
        assert!(!holds_process(std::process::id() as i32));
        assert!(holds_process(i32::MAX));
    }
}
