//! A shared budget for processes the helper starts on its own.

use std::collections::{BTreeMap, VecDeque};
use std::sync::{Mutex, PoisonError};
use std::time::{Duration, Instant};

use jdesk_core::record::Agent;
use serde::{Deserialize, Serialize};

use crate::log::Log;

const LIMIT: usize = 20;
const WINDOW: Duration = Duration::from_hours(1);

#[derive(Clone, Copy)]
pub(super) enum Reason {
    Offers,
    OutsideChats,
    PlanFigures,
    SignIns,
    Summaries,
    Versions,
}

impl Reason {
    fn name(self) -> &'static str {
        match self {
            Self::Offers => "offers",
            Self::OutsideChats => "outside chats",
            Self::PlanFigures => "plan figures",
            Self::SignIns => "sign-ins",
            Self::Summaries => "summaries",
            Self::Versions => "versions",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct StartCount {
    pub agent: Agent,
    pub total: usize,
    pub reasons: BTreeMap<String, usize>,
}

impl StartCount {
    pub fn reasons(&self) -> String {
        self.reasons
            .iter()
            .map(|(reason, count)| format!("{reason}: {count}"))
            .collect::<Vec<_>>()
            .join(", ")
    }
}

#[derive(Default)]
pub(super) struct AutomaticStarts(Mutex<BTreeMap<&'static str, Hour>>);

#[derive(Default)]
struct Hour {
    starts: VecDeque<(Instant, Reason)>,
    warned_at: Option<Instant>,
}

impl Hour {
    fn expire(&mut self, now: Instant) {
        while self
            .starts
            .front()
            .is_some_and(|(start, _)| now.duration_since(*start) >= WINDOW)
        {
            self.starts.pop_front();
        }
    }

    fn count(&self, agent: Agent) -> StartCount {
        let mut reasons = BTreeMap::new();
        for (_, reason) in &self.starts {
            *reasons.entry(reason.name().to_string()).or_default() += 1;
        }
        StartCount {
            agent,
            total: self.starts.len(),
            reasons,
        }
    }
}

impl AutomaticStarts {
    pub(super) fn take(&self, agent: Agent, reason: Reason, log: &Log) -> bool {
        let mut agents = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        let now = Instant::now();
        let hour = agents.entry(agent.name()).or_default();
        hour.expire(now);
        if hour.starts.len() < LIMIT {
            hour.starts.push_back((now, reason));
            return true;
        }
        if hour
            .warned_at
            .is_none_or(|at| now.duration_since(at) >= WINDOW)
        {
            hour.warned_at = Some(now);
            let reasons = hour.count(agent).reasons();
            drop(agents);
            log.warn(&format!(
                "{} reached the limit for automatic starts ({reasons})",
                agent.title()
            ));
        }
        false
    }

    pub(super) fn counts(&self) -> Vec<StartCount> {
        let mut agents = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        let now = Instant::now();
        Agent::ALL
            .into_iter()
            .map(|agent| {
                let hour = agents.entry(agent.name()).or_default();
                hour.expire(now);
                hour.count(agent)
            })
            .collect()
    }
}
