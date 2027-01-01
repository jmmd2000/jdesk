//! Checks for changes to the agent's sign-in without opening its credential file.

use std::path::PathBuf;
use std::process::Stdio;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use futures_util::future::join_all;
use jdesk_core::record::Agent;
use tokio::process::Command;
use tokio::time::{MissedTickBehavior, interval, timeout};

use super::{Services, agents, offers};
use crate::environment::Environment;

const CHECK_EVERY: Duration = Duration::from_secs(20);
/// A check starts the agent, so one that fails is not tried again at every look.
const RETRY_AFTER: Duration = Duration::from_secs(5 * 60);
const STATUS_LIMIT: Duration = Duration::from_secs(5);

#[derive(PartialEq, Eq)]
enum SignIn {
    File(PathBuf, SystemTime),
    Status(bool),
}

pub async fn watch(services: &Services) {
    join_all(Agent::ALL.map(|kind| watch_one(services, kind))).await;
}

async fn watch_one(services: &Services, kind: Agent) {
    let mut timer = interval(CHECK_EVERY);
    timer.set_missed_tick_behavior(MissedTickBehavior::Delay);
    let mut checked = None;
    let mut failed: Option<(SignIn, Instant)> = None;
    loop {
        timer.tick().await;
        if services.places.is_closed() {
            return;
        }
        let Some(current) = sample(services, kind).await else {
            continue;
        };
        if checked.as_ref() == Some(&current) {
            continue;
        }
        let has_just_failed = failed
            .as_ref()
            .is_some_and(|(sign_in, at)| *sign_in == current && at.elapsed() < RETRY_AFTER);
        if has_just_failed {
            continue;
        }
        if (checked.is_none() && current.was_checked(services, kind).await)
            || offers::check(services, kind).await.is_ok()
        {
            checked = Some(current);
        } else {
            failed = Some((current, Instant::now()));
        }
    }
}

impl SignIn {
    /// At startup, a check that already saw this sign-in stays fresh.
    async fn was_checked(&self, services: &Services, kind: Agent) -> bool {
        match self {
            SignIn::File(_, modified) => {
                let Ok(modified) = modified.duration_since(UNIX_EPOCH) else {
                    return false;
                };
                services
                    .readers
                    .read(move |reader| reader.offer_seen_at(kind))
                    .await
                    .ok()
                    .flatten()
                    .and_then(|seen| u64::try_from(seen).ok())
                    .is_some_and(|seen| Duration::from_millis(seen) >= modified)
            }
            SignIn::Status(is_signed_in) => {
                let is_signed_in = *is_signed_in;
                services
                    .readers
                    .read(move |reader| reader.is_signed_in(kind))
                    .await
                    .is_ok_and(|saved| saved == Some(is_signed_in))
            }
        }
    }
}

async fn sample(services: &Services, kind: Agent) -> Option<SignIn> {
    let environment = services.environment();
    for file in credential_files(&environment, kind) {
        if let Ok(info) = tokio::fs::metadata(&file).await
            && info.is_file()
            && let Ok(modified) = info.modified()
        {
            return Some(SignIn::File(file, modified));
        }
    }
    sign_in_status(services, &environment, kind)
        .await
        .map(SignIn::Status)
}

/// Where the agent can keep its sign-in, the newest name first.
fn credential_files(environment: &Environment, kind: Agent) -> Vec<PathBuf> {
    let Some(home) = environment.home() else {
        return Vec::new();
    };
    let folder = |variable, default| match environment.variables().get(variable) {
        Some(folder) => PathBuf::from(folder),
        None => home.join(default),
    };
    let files = match kind {
        Agent::Claude => vec![folder("CLAUDE_CONFIG_DIR", ".claude").join(".credentials.json")],
        Agent::Codex => vec![folder("CODEX_HOME", ".codex").join("auth.json")],
        Agent::Antigravity => {
            let folder = home.join(".gemini/antigravity-cli");
            vec![
                folder.join("antigravity-oauth-token-unified"),
                folder.join("antigravity-oauth-token"),
            ]
        }
    };
    files
        .into_iter()
        .filter(|file| file.is_absolute())
        .collect()
}

/// A keyring has no file time. Only the status command's exit code is kept.
async fn sign_in_status(
    services: &Services,
    environment: &Environment,
    kind: Agent,
) -> Option<bool> {
    let program = environment.find_agent(agents::program_of(kind))?;
    let arguments = match kind {
        Agent::Claude => ["auth", "status"],
        Agent::Codex => ["login", "status"],
        Agent::Antigravity => ["login", "--status"],
    };
    let mut command = Command::new(program);
    let status = command
        .args(arguments)
        .env_clear()
        .envs(environment.for_agent(&services.session_file))
        .current_dir(services.data.root())
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .kill_on_drop(true)
        .status();
    match timeout(STATUS_LIMIT, status).await.ok()?.ok()?.code()? {
        0 => Some(true),
        1 => Some(false),
        _ => None,
    }
}
