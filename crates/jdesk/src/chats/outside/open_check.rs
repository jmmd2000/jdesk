//! Finds out whether another program has a session open. Two programs that write one session lose each other's turns.

use std::fs;
use std::path::Path;
use std::process::Stdio;
use std::time::Duration;

use jdesk_core::agent::{Agent, ForeignProcess, Holder, OpenCheck};
use jdesk_core::record::OutsideSession;
use serde_json::json;
use tokio::process::Command;
use tokio::time::timeout;

use super::super::Services;
use super::super::error::ChatError;
use super::holder::has_ended;
use super::seat::Lease;
use crate::acp::error_value;
use crate::scope::Scopes;

const LIST_LIMIT: Duration = Duration::from_secs(5);

/// Fails with `OpenElsewhere` when another program has the session open, and when nothing can tell.
pub async fn check_not_open(
    services: &Services,
    session: &OutsideSession,
) -> Result<(), ChatError> {
    let agent = services.agent(session.agent).await?;
    let is_open = match agent.open_check() {
        OpenCheck::List { program, arguments } => {
            other_holders(services, agent.as_ref(), session, program, arguments)
                .await
                .map(|holders| !holders.is_empty())
        }
        OpenCheck::Resume => {
            let lease = services
                .outside
                .seat(session.agent)
                .take(services, None)
                .await?;
            is_refused(lease, session).await
        }
        OpenCheck::Processes { program, shared } => {
            is_near_a_process(services, session, program, shared).await
        }
        OpenCheck::None => Err("the agent has no way to tell".to_string()),
    };
    match is_open {
        Ok(false) => Ok(()),
        Ok(true) => Err(ChatError::OpenElsewhere),
        Err(reason) => {
            let log = &services.log;
            log.trouble(
                &format!(
                    "could not tell whether another program has a session of {} open",
                    session.agent.title()
                ),
                &reason,
            );
            Err(ChatError::OpenElsewhere)
        }
    }
}

/// The processes that have the session open, without jdesk's own.
pub(super) async fn other_holders(
    services: &Services,
    agent: &dyn Agent,
    session: &OutsideSession,
    program: &str,
    arguments: &[&str],
) -> Result<Vec<Holder>, String> {
    let path = services.environment().find_agent(program);
    let path = path.ok_or_else(|| format!("there is no program {program}"))?;
    let run = Command::new(path)
        .args(arguments)
        .env_clear()
        .envs(services.environment().for_agent(&services.session_file))
        .current_dir(services.data.root())
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .kill_on_drop(true)
        .output();
    let output = timeout(LIST_LIMIT, run)
        .await
        .map_err(|_| format!("{program} took too long"))?
        .map_err(|error| format!("{program} did not run: {error}"))?;
    if !output.status.success() {
        return Err(format!("{program} failed"));
    }
    let text = String::from_utf8_lossy(&output.stdout);
    let mut holders = agent
        .holders(&text, &session.session_id)
        .ok_or_else(|| format!("the list of {program} can't be read"))?;
    holders.retain(|holder| {
        !services.scopes.hold_process(holder.process) && !has_ended(holder.process)
    });
    Ok(holders)
}

/// Resumes the session for a moment. The agent keeps it from others until its process ends, so that is ended too.
async fn is_refused(mut lease: Lease, session: &OutsideSession) -> Result<bool, String> {
    let params = json!({
        "sessionId": session.session_id,
        "cwd": session.folder,
        "mcpServers": [],
    });
    let answered = lease.ask("session/resume", params).await;
    let agent = lease.agent.clone();
    lease.leave().await.map_err(|error| error.to_string())?;
    let error = match answered.map_err(|error| error.to_string())?.reply {
        Ok(_) => return Ok(false),
        Err(error) => error_value(&error),
    };
    if agent.session_is_open_elsewhere(&error) {
        return Ok(true);
    }
    // Nobody can have a session that is gone. The chat then goes on in a new one.
    if agent.session_is_gone(&error) {
        return Ok(false);
    }
    Err("the agent refused to resume it".to_string())
}

async fn is_near_a_process(
    services: &Services,
    session: &OutsideSession,
    program: &'static str,
    shared: &'static [&'static str],
) -> Result<bool, String> {
    let (scopes, session) = (services.scopes.clone(), session.clone());
    let look = move || {
        let processes = foreign_processes(&scopes, program)?;
        Ok(processes
            .iter()
            .any(|process| process.may_hold(&session.session_id, &session.folder, shared)))
    };
    let looked = tokio::task::spawn_blocking(look).await;
    looked
        .map_err(|error| error.to_string())?
        .map_err(|error: std::io::Error| error.to_string())
}

/// The processes of a program that this helper did not start.
fn foreign_processes(scopes: &Scopes, program: &str) -> std::io::Result<Vec<ForeignProcess>> {
    let mut found = Vec::new();
    for entry in fs::read_dir("/proc")? {
        let path = entry?.path();
        let process: Option<i32> = path
            .file_name()
            .and_then(|name| name.to_str()?.parse().ok());
        let Some(process) = process else {
            continue;
        };
        // It has ended since, or it only waits to be cleared away.
        let Ok(command) = fs::read_to_string(path.join("cmdline")) else {
            continue;
        };
        let mut arguments = command.split_terminator('\0').map(str::to_string);
        let is_of_program = arguments.next().is_some_and(|first| {
            Path::new(&first)
                .file_name()
                .is_some_and(|name| name == program)
        });
        if !is_of_program || scopes.hold_process(process) {
            continue;
        }
        let folder = fs::read_link(path.join("cwd")).ok();
        found.push(ForeignProcess {
            folder: folder.map(|folder| folder.display().to_string()),
            arguments: arguments.collect(),
        });
    }
    Ok(found)
}
