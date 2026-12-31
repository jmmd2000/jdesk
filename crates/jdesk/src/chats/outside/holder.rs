//! Closes another program's agent that has a session open and does nothing, so that the chat can go on here.

use std::fs;
use std::io;
use std::os::fd::OwnedFd;
use std::os::unix::fs::MetadataExt;
use std::path::Path;

use jdesk_core::agent::{Agent, Holder, OpenCheck};
use jdesk_core::record::OutsideSession;
use rustix::event::{PollFd, PollFlags, Timespec, poll};
use rustix::process::{Pid, PidfdFlags, Signal, getuid, pidfd_open, pidfd_send_signal};

use super::super::Services;
use super::super::error::ChatError;
use super::open_check::{check_not_open, other_holders};
use crate::error::HelperError;

/// How long the agent gets to save its session and end.
const CLOSE_LIMIT: Timespec = Timespec {
    tv_sec: 10,
    tv_nsec: 0,
};
const SHELLS: [&str; 6] = ["sh", "bash", "zsh", "dash", "fish", "ksh"];

/// A process that can be closed. The descriptor stays that of this one, also when its number is given to another.
struct Closable {
    /// Names the process as it is now. Another one with its number has another name.
    name: String,
    descriptor: OwnedFd,
}

/// What `/proc` says of a process.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Process {
    user: u32,
    program: String,
    /// When it started, by the kernel's own count. The clock on the wall can be set, so it could not tell.
    started: u64,
    has_terminal: bool,
    /// It has a shell for a child. An agent runs each command in one, also a command that it left in the background.
    runs_command: bool,
}

/// The name of the process that has the session open, when it can be closed now.
pub async fn closable(services: &Services, session: &OutsideSession) -> Option<String> {
    match find(services, session).await {
        Ok(Found::Closable(process)) => Some(process.name),
        _ => None,
    }
}

/// Closes the process that has the session open, and looks again. `name` is what `closable` gave. Fails with
/// `OpenElsewhere` when that process can't be closed any more, or another one has the session.
pub async fn close(
    services: &Services,
    session: &OutsideSession,
    name: &str,
) -> Result<(), ChatError> {
    match find(services, session).await {
        Ok(Found::Closable(process)) if process.name == name => process.close().await?,
        Ok(Found::Nothing) => {}
        Ok(Found::Closable(_) | Found::NotClosable) => return Err(ChatError::OpenElsewhere),
        Err(reason) => {
            let log = &services.log;
            log.warn(&format!("could not tell what has a session open: {reason}"));
            return Err(ChatError::OpenElsewhere);
        }
    }
    check_not_open(services, session).await
}

enum Found {
    Nothing,
    NotClosable,
    Closable(Closable),
}

async fn find(services: &Services, session: &OutsideSession) -> Result<Found, String> {
    let agent = services
        .agent(session.agent)
        .await
        .map_err(|error| error.to_string())?;
    let OpenCheck::List { program, arguments } = agent.open_check() else {
        return Ok(Found::NotClosable);
    };
    let holders = other_holders(services, agent.as_ref(), session, program, arguments).await?;
    let holder = match holders.as_slice() {
        [] => return Ok(Found::Nothing),
        [holder] => holder,
        _ => return Ok(Found::NotClosable),
    };
    // It comes before the look, so that the look is at the process that would be closed.
    let descriptor = Pid::from_raw(holder.process)
        .and_then(|process| pidfd_open(process, PidfdFlags::NONBLOCK).ok());
    let (Some(descriptor), Ok(process)) = (descriptor, read_process(holder.process)) else {
        return Ok(Found::NotClosable);
    };
    if !may_close(agent.as_ref(), holder, &process, getuid().as_raw()) {
        return Ok(Found::NotClosable);
    }
    let opened_at = holder.opened_at.unwrap_or_default();
    let name = format!("{}-{}-{opened_at}", holder.process, process.started);
    Ok(Found::Closable(Closable { name, descriptor }))
}

/// Only an idle agent of the same user that no terminal shows and that runs no command.
fn may_close(agent: &dyn Agent, holder: &Holder, process: &Process, user: u32) -> bool {
    holder.is_idle
        && process.user == user
        && agent.is_own_program(&process.program)
        && !process.has_terminal
        && !process.runs_command
}

impl Closable {
    async fn close(self) -> Result<(), ChatError> {
        // It fails only for a process that has ended.
        let _ = pidfd_send_signal(&self.descriptor, Signal::TERM);
        let waited = tokio::task::spawn_blocking(move || wait_for_end(&self.descriptor)).await;
        match waited.map_err(HelperError::Task)? {
            true => Ok(()),
            false => Err(ChatError::NotClosed),
        }
    }
}

/// Whether the process ended in time. Its descriptor can be read once it has.
fn wait_for_end(descriptor: &OwnedFd) -> bool {
    let mut watched = [PollFd::new(descriptor, PollFlags::IN)];
    matches!(poll(&mut watched, Some(&CLOSE_LIMIT)), Ok(count) if count > 0)
}

fn read_process(id: i32) -> io::Result<Process> {
    let folder = format!("/proc/{id}");
    let folder = Path::new(&folder);
    let stat = fs::read_to_string(folder.join("stat"))?;
    let stat = read_stat(&stat).ok_or(io::ErrorKind::InvalidData)?;
    Ok(Process {
        user: fs::metadata(folder)?.uid(),
        program: fs::read_link(folder.join("exe"))?.display().to_string(),
        started: stat.started,
        has_terminal: stat.has_terminal,
        runs_command: has_shell_child(id)?,
    })
}

/// Whether a process that was listed is gone. One that only waits to be cleared away has no session open either.
pub(super) fn has_ended(id: i32) -> bool {
    let stat = fs::read_to_string(format!("/proc/{id}/stat"));
    stat.ok()
        .and_then(|text| read_stat(&text))
        .is_none_or(|stat| stat.is_dead)
}

struct Stat {
    is_dead: bool,
    parent: i32,
    has_terminal: bool,
    started: u64,
}

fn read_stat(text: &str) -> Option<Stat> {
    // The name comes before this, in brackets, and can hold anything.
    let (_, rest) = text.rsplit_once(')')?;
    let fields: Vec<&str> = rest.split_whitespace().collect();
    Some(Stat {
        is_dead: *fields.first()? == "Z",
        parent: fields.get(1)?.parse().ok()?,
        has_terminal: *fields.get(4)? != "0",
        started: fields.get(19)?.parse().ok()?,
    })
}

fn has_shell_child(id: i32) -> io::Result<bool> {
    for entry in fs::read_dir("/proc")? {
        let folder = entry?.path();
        // Most entries are no process, and one may have ended since.
        let Ok(text) = fs::read_to_string(folder.join("stat")) else {
            continue;
        };
        let is_child = read_stat(&text).is_some_and(|stat| stat.parent == id);
        if is_child && is_shell(&fs::read_to_string(folder.join("cmdline")).unwrap_or_default()) {
            return Ok(true);
        }
    }
    Ok(false)
}

/// `command` is as `/proc` has it, with a zero byte after each argument.
fn is_shell(command: &str) -> bool {
    let program = command.split('\0').next().unwrap_or_default();
    let name = program.rsplit('/').next().unwrap_or_default();
    SHELLS.contains(&name.trim_start_matches('-'))
}

#[cfg(test)]
mod tests {
    use jdesk_core::claude::{ClaudeAgent, command};

    use super::*;

    const USER: u32 = 1000;

    #[test]
    fn only_an_idle_agent_of_the_user_with_no_terminal_and_no_command_is_closed() {
        let agent = ClaudeAgent::new(command(Path::new(""), Path::new("")));
        let holder = Holder {
            process: 7,
            opened_at: Some(1),
            is_idle: true,
        };
        let process = Process {
            user: USER,
            program: "/home/me/.claude/remote/2.1.0".to_string(),
            started: 40,
            has_terminal: false,
            runs_command: false,
        };
        let may = |holder: &Holder, process: &Process| may_close(&agent, holder, process, USER);
        assert!(may(&holder, &process));

        let busy = Holder {
            is_idle: false,
            ..holder.clone()
        };
        assert!(!may(&busy, &process));
        for changed in [
            Process {
                user: 0,
                ..process.clone()
            },
            Process {
                program: "/usr/bin/sleep".to_string(),
                ..process.clone()
            },
            Process {
                has_terminal: true,
                ..process.clone()
            },
            Process {
                runs_command: true,
                ..process.clone()
            },
        ] {
            assert!(!may(&holder, &changed), "{changed:?}");
        }
    }

    #[test]
    fn a_name_with_brackets_and_spaces_does_not_move_the_fields_of_a_process() {
        let rest = "S 41 7 7 34816 7 0 0 0 0 0 0 0 0 0 20 0 1 0 1234 0";
        let stat = read_stat(&format!("9 (a) b (c)) {rest}")).unwrap();
        assert_eq!(stat.parent, 41);
        assert!(stat.has_terminal);
        assert_eq!(stat.started, 1234);
    }

    #[test]
    fn a_shell_is_known_by_its_name() {
        assert!(is_shell("/usr/bin/zsh\0-c\0sleep 60\0"));
        assert!(is_shell("-bash\0"));
        assert!(!is_shell("npm exec server\0"));
        assert!(!is_shell("/usr/bin/node\0/opt/bash\0"));
    }
}
