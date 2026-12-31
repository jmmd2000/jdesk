//! The agents this helper can start.

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::Arc;

use jdesk_core::agent::{Agent, AgentCommand, StandardAgent};
use jdesk_core::record::Agent as AgentKind;

/// No real agent has an adapter yet, so only a test, which has a fake one, can start any.
pub struct Agents {
    pub fake: Option<PathBuf>,
}

impl Agents {
    pub fn find(&self, kind: AgentKind) -> Option<Arc<dyn Agent>> {
        let program = self.fake.as_ref()?.display().to_string();
        Some(Arc::new(StandardAgent {
            kind,
            command: AgentCommand {
                program,
                arguments: Vec::new(),
                environment: BTreeMap::new(),
            },
            trust_files: vec![".mcp.json", ".claude/settings.json"],
        }))
    }
}
