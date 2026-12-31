//! Finds an agent, or Node, that was installed after the helper started.

use std::sync::Arc;
use std::time::Duration;

use jdesk_core::api::{AgentProblem, HelperEvent};
use jdesk_core::record::Agent;

use super::Services;

/// How long the login shell is left alone when nobody waits for it.
const REST: Duration = Duration::from_secs(60);

/// Whether a new `PATH` can put it right.
pub fn may_help(problem: &AgentProblem) -> bool {
    matches!(
        problem,
        AgentProblem::NotInstalled { .. } | AgentProblem::NoNode
    )
}

/// Reads the login shell again on a task of its own, and tells every client when one of these agents can start now.
pub fn in_background(services: &Arc<Services>, missing: Vec<Agent>) {
    if missing.is_empty() {
        return;
    }
    let services = Arc::clone(services);
    tokio::spawn(async move {
        services.login_shell.read_again(REST).await;
        for kind in missing {
            if services.agent(kind).await.is_ok() {
                services.writer.tell(HelperEvent::AgentsChanged);
                return;
            }
        }
    });
}

/// Reads the login shell again if that can help this agent, for a user who waits.
pub async fn now(services: &Services, problem: &AgentProblem) {
    if may_help(problem) {
        services.login_shell.read_again(Duration::ZERO).await;
    }
}
