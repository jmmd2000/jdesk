//! Asks an agent how much of its plan is used, for an agent that tells it only when it is asked.
//!
//! What is sent is always the agent's own `quota_command`. For an agent with no such command it would be a prompt that
//! costs tokens, so that one is never asked.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use jdesk_core::agent::{Agent as AgentRules, Translated};
use jdesk_core::line::{LinePlace, RawLine, SentRequests};
use jdesk_core::quota::MeterNews;
use jdesk_core::record::Agent;
use serde_json::json;

use super::Services;
use super::beside::SideSession;
use super::places::SidePlace;
use super::quota_reply::said_by_agent;
use crate::acp::AgentError;
use crate::clock;
use crate::error::HelperError;

/// How old the figures may be when a turn of the agent ends.
const OLDEST_AFTER_TURN: Duration = Duration::from_secs(5 * 60);
/// How old they may be when a client asks for them.
const OLDEST_WHEN_ASKED: Duration = Duration::from_secs(15 * 60);

/// What has been asked since the helper started.
#[derive(Default)]
pub struct PlanChecks {
    is_asking: AtomicBool,
    tries: Mutex<Tries>,
}

#[derive(Default)]
struct Tries {
    /// When each agent was last asked. One that fails to answer is not asked again at once.
    asked_at: BTreeMap<&'static str, Instant>,
    /// The agents whose last answer was no use.
    failed: BTreeSet<&'static str>,
}

impl PlanChecks {
    fn tries(&self) -> MutexGuard<'_, Tries> {
        self.tries.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn is_due(&self, agent: Agent, oldest: Duration) -> bool {
        let tries = self.tries();
        let asked_at = tries.asked_at.get(agent.name());
        asked_at.is_none_or(|asked_at| asked_at.elapsed() >= oldest)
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

/// Asks those of the agents that have a command for it and whose figures are older than `oldest`, on a task of its own.
/// Only one is asked at a time.
fn check(services: &Arc<Services>, agents: Vec<Agent>, oldest: Duration) {
    let agents: Vec<Arc<dyn AgentRules>> = agents
        .into_iter()
        .filter(|kind| services.plan_checks.is_due(*kind, oldest))
        .filter_map(|kind| services.agent(kind).ok())
        .filter(|agent| agent.quota_command().is_some())
        .collect();
    if agents.is_empty() || services.plan_checks.is_asking.swap(true, Ordering::Relaxed) {
        return;
    }
    let services = Arc::clone(services);
    tokio::spawn(async move {
        for agent in agents {
            if let Err(error) = check_one(&services, agent, oldest).await {
                let log = &services.log;
                log.error(&format!("could not keep the figures of a plan: {error}"));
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
    let now = Instant::now();
    let checks = &services.plan_checks;
    checks.tries().asked_at.insert(kind.name(), now);
    let answer = ask(services, agent, &place).await;
    drop(place);
    if services.places.is_closed() {
        return Ok(());
    }
    match answer {
        Ok(meters) => {
            checks.tries().failed.remove(kind.name());
            services.writer.save_meters(kind, meters).await
        }
        Err(error) => {
            if checks.tries().failed.insert(kind.name()) {
                let log = &services.log;
                log.warn(&format!(
                    "{} did not tell how much of its plan is used: {error}",
                    kind.title()
                ));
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
    let command = agent
        .quota_command()
        .ok_or_else(|| refused("it has no command for that"))?;
    let session = SideSession::open(services, Arc::clone(&agent), place).await?;
    let params = json!({
        "sessionId": session.id,
        "prompt": [{ "type": "text", "text": command }],
    });
    let answered = session.agent.ask("session/prompt", params, what).await;
    let text = said_in(agent.as_ref(), &session.agent.take_updates());
    session.end().await?;
    answered?;
    agent
        .quota_from_text(&text)
        .ok_or_else(|| refused("its reply names no limit"))
}

/// What the agent says in these `session/update` lines.
fn said_in(agent: &dyn AgentRules, updates: &[String]) -> String {
    let mut text = String::new();
    for (number, line) in (0..).zip(updates) {
        let place = LinePlace {
            segment_id: String::new(),
            number,
        };
        let line = RawLine::new(place, line);
        if let Translated::Update(changes) = agent.translate(&line, &SentRequests::default()) {
            text.push_str(&said_by_agent(&changes));
        }
    }
    text
}
