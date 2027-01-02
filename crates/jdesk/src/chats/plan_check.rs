//! Asks an agent how much of its plan is used. An agent may also tell it by itself, as a turn runs in jdesk. What is used
//! outside jdesk is only known by asking.
//!
//! What is sent is the request `quota/status` or the agent's own `quota_command`. Neither costs tokens. An agent with
//! neither is never asked, because the text of a command would be a prompt to it.

use std::collections::BTreeMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use jdesk_core::agent::Agent as AgentRules;
use jdesk_core::quota::{MeterNews, read_meters};
use jdesk_core::record::Agent;
use serde_json::json;

use super::beside::{Opening, SideSession};
use super::places::SidePlace;
use super::{Reason, Services};
use crate::acp::AgentError;
use crate::clock;
use crate::error::HelperError;

/// How old the figures may be when a turn of the agent ends.
const OLDEST_AFTER_TURN: Duration = Duration::from_secs(5 * 60);
/// How old they may be when a client asks for them. An open Usage panel asks once a minute, and each answer takes a start of the agent.
const OLDEST_WHEN_ASKED: Duration = Duration::from_secs(5 * 60);
/// How long an agent is left alone after an answer that was no use.
const AFTER_FAILURE: Duration = Duration::from_secs(15 * 60);

/// What has been asked since the helper started.
#[derive(Default)]
pub struct PlanChecks {
    is_asking: AtomicBool,
    tries: Mutex<Tries>,
}

#[derive(Default)]
struct Tries {
    /// When each agent last gave an answer that was no use. One that answered well since is not in it.
    failed_at: BTreeMap<&'static str, Instant>,
    /// The session that each `quota_command` was sent in. It is used again, because an agent keeps every session.
    sessions: BTreeMap<&'static str, String>,
}

impl PlanChecks {
    fn tries(&self) -> MutexGuard<'_, Tries> {
        self.tries.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn has_just_failed(&self, agent: Agent) -> bool {
        let tries = self.tries();
        let failed_at = tries.failed_at.get(agent.name());
        failed_at.is_some_and(|failed_at| failed_at.elapsed() < AFTER_FAILURE)
    }
}

/// Call it when a turn of the agent has ended.
pub fn after_turn(services: &Arc<Services>, agent: Agent) {
    check(services, vec![agent], OLDEST_AFTER_TURN);
}

/// Call it when a client asks for the figures of every plan.
pub fn when_asked(services: &Arc<Services>) {
    check(services, Agent::ALL.to_vec(), OLDEST_WHEN_ASKED);
}

/// Asks those of the agents that can be asked and whose figures are older than `oldest`, on a task of its own.
/// Only one is asked at a time.
fn check(services: &Arc<Services>, agents: Vec<Agent>, oldest: Duration) {
    let agents: Vec<Agent> = agents
        .into_iter()
        .filter(|kind| !services.plan_checks.has_just_failed(*kind))
        .collect();
    if agents.is_empty() || services.plan_checks.is_asking.swap(true, Ordering::Relaxed) {
        return;
    }
    let services = Arc::clone(services);
    tokio::spawn(async move {
        for kind in agents {
            let Ok(agent) = services.agent(kind).await else {
                continue;
            };
            if !agent.answers_quota_status() && agent.quota_command().is_none() {
                continue;
            }
            if let Err(error) = check_one(&services, agent, oldest).await {
                let log = &services.log;
                log.failure("could not keep the figures of a plan", &error);
            }
        }
        let is_asking = &services.plan_checks.is_asking;
        is_asking.store(false, Ordering::Relaxed);
    });
}

/// With no free place, the agent is left for the next call.
async fn check_one(
    services: &Services,
    agent: Arc<dyn AgentRules>,
    oldest: Duration,
) -> Result<(), HelperError> {
    let kind = agent.kind();
    let readers = &services.readers;
    let seen_at = readers
        .read(move |reader| reader.quota_seen_at(kind))
        .await?;
    if seen_at.is_some_and(|seen_at| is_newer(seen_at, oldest)) {
        return Ok(());
    }
    let Some(place) = services.places.take_free(&format!("plan-{}", kind.name())) else {
        return Ok(());
    };
    let checks = &services.plan_checks;
    let answer = ask(services, agent, &place).await;
    drop(place);
    if services.places.is_closed() {
        return Ok(());
    }
    match answer {
        Err(AgentError::AutomaticStartLimit) => Ok(()),
        Ok(meters) => {
            checks.tries().failed_at.remove(kind.name());
            services.writer.save_meters(kind, meters).await
        }
        Err(error) => {
            let earlier = checks.tries().failed_at.insert(kind.name(), Instant::now());
            if earlier.is_none() {
                let log = &services.log;
                log.trouble(
                    &format!("{} did not tell how much of its plan is used", kind.title()),
                    &error,
                );
            }
            Ok(())
        }
    }
}

/// The clock can jump back, so figures from the future count as old.
fn is_newer(seen_at: i64, oldest: Duration) -> bool {
    let age = clock::now_milliseconds() - seen_at;
    u64::try_from(age).is_ok_and(|age| Duration::from_millis(age) < oldest)
}

async fn ask(
    services: &Services,
    agent: Arc<dyn AgentRules>,
    place: &SidePlace,
) -> Result<Vec<MeterNews>, AgentError> {
    let what = "to tell of its plan";
    let refused = |reason: &str| AgentError::Refused {
        what: what.to_string(),
        reason: reason.to_string(),
    };
    if agent.answers_quota_status() {
        let opening = Opening {
            reason: Some(Reason::PlanFigures),
            meta: agent.bare_session(),
            ..Opening::default()
        };
        let session = SideSession::open(services, agent, place, opening).await?;
        let status = session.agent.ask("quota/status", json!({}), what).await;
        session.end().await?;
        let meters = read_meters(&status?);
        if meters.is_empty() {
            return Err(refused("its reply names no limit"));
        }
        return Ok(meters);
    }
    let command = agent
        .quota_command()
        .ok_or_else(|| refused("it has no command for that"))?;
    let name = agent.kind().name();
    let earlier = services.plan_checks.tries().sessions.get(name).cloned();
    let open = SideSession::open(
        services,
        Arc::clone(&agent),
        place,
        Opening {
            earlier: earlier.as_deref(),
            reason: Some(Reason::PlanFigures),
            ..Opening::default()
        },
    );
    let session = open.await?;
    let id = session.id.clone();
    services.plan_checks.tries().sessions.insert(name, id);
    let params = json!({
        "sessionId": session.id,
        "prompt": [{ "type": "text", "text": command }],
    });
    let answered = session.agent.ask("session/prompt", params, what).await;
    let text = session.take_words(agent.as_ref());
    session.end().await?;
    answered?;
    agent
        .quota_from_text(&text)
        .ok_or_else(|| refused("its reply names no limit"))
}
