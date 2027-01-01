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
/// Codex writes its file again each time it starts, for a check too. So a file that is only written again is checked this often.
const REST_AFTER_CHECK: Duration = Duration::from_secs(30 * 60);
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
    let mut seen = Seen::default();
    loop {
        timer.tick().await;
        if services.places.is_closed() {
            return;
        }
        let Some(current) = sample(services, kind).await else {
            continue;
        };
        if !seen.needs_check(&current, Instant::now()) {
            continue;
        }
        if seen.sign_in.is_none() && current.was_checked(services, kind).await {
            seen.sign_in = Some(current);
            continue;
        }
        let is_checked = offers::check(services, kind).await.is_ok();
        seen = Seen::after_check(current, is_checked, Instant::now());
    }
}

/// The sign-in at the last look that counted.
#[derive(Default)]
struct Seen {
    sign_in: Option<SignIn>,
    has_failed: bool,
    /// When the same sign-in may be checked again.
    rests_until: Option<Instant>,
}

impl Seen {
    fn after_check(sign_in: SignIn, is_checked: bool, now: Instant) -> Self {
        let rest = if is_checked {
            REST_AFTER_CHECK
        } else {
            RETRY_AFTER
        };
        Self {
            sign_in: Some(sign_in),
            has_failed: !is_checked,
            rests_until: Some(now + rest),
        }
    }

    /// A new file, or a change between signed in and signed out, is checked at once.
    fn needs_check(&self, current: &SignIn, now: Instant) -> bool {
        let Some(seen) = &self.sign_in else {
            return true;
        };
        let is_same_place = match (seen, current) {
            (SignIn::File(seen, _), SignIn::File(current, _)) => seen == current,
            _ => seen == current,
        };
        if !is_same_place {
            return true;
        }
        let is_rested = self.rests_until.is_none_or(|until| now >= until);
        is_rested && (self.has_failed || seen != current)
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

#[cfg(test)]
mod tests {
    use super::*;

    fn file(written_at: u64) -> SignIn {
        let modified = UNIX_EPOCH + Duration::from_secs(written_at);
        SignIn::File(PathBuf::from("/home/someone/auth.json"), modified)
    }

    #[test]
    fn a_file_that_its_own_check_writes_again_is_left_alone_for_a_while() {
        let start = Instant::now();
        let seen = Seen::after_check(file(1), true, start);
        for (number, seconds) in (20..30 * 60).step_by(20).enumerate() {
            let now = start + Duration::from_secs(seconds);
            assert!(!seen.needs_check(&file(2 + number as u64), now));
        }
        assert!(seen.needs_check(&file(200), start + REST_AFTER_CHECK));
        assert!(!seen.needs_check(&file(1), start + REST_AFTER_CHECK));
    }

    #[test]
    fn a_sign_in_after_a_sign_out_is_checked_at_once() {
        let now = Instant::now();
        assert!(Seen::default().needs_check(&file(1), now));
        let signed_out = Seen::after_check(SignIn::Status(false), true, now);
        assert!(!signed_out.needs_check(&SignIn::Status(false), now));
        assert!(signed_out.needs_check(&SignIn::Status(true), now));
        assert!(signed_out.needs_check(&file(1), now));
    }

    #[test]
    fn a_failed_check_is_tried_again_after_a_rest() {
        let start = Instant::now();
        let seen = Seen::after_check(file(1), false, start);
        assert!(!seen.needs_check(&file(1), start + CHECK_EVERY));
        assert!(!seen.needs_check(&file(2), start + CHECK_EVERY));
        assert!(seen.needs_check(&file(1), start + RETRY_AFTER));
    }
}
