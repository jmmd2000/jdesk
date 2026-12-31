//! What the adapters for Claude and Codex have in common. Both are npm packages that `node` runs.

use std::collections::BTreeMap;
use std::path::Path;

use serde_json::{Value, json};

use crate::agent::AgentCommand;

/// The command that runs a package. `adapters` is the folder whose `node_modules` holds it.
pub fn adapter_command(
    adapters: &Path,
    package: &str,
    environment: BTreeMap<String, String>,
) -> AgentCommand {
    let program = adapters
        .join("node_modules/@agentclientprotocol")
        .join(package)
        .join("dist/index.js");
    AgentCommand {
        program: "node".to_string(),
        arguments: vec![program.display().to_string()],
        environment,
    }
}

/// Adds the cursors with which an adapter reads on in a chat from where the last read stopped.
pub fn with_cursors(mut capabilities: Value) -> Value {
    capabilities["session"] = json!({ "cursors": {} });
    capabilities
}

/// Whether the adapter can read a chat without opening it, by its reply to `initialize`.
pub fn reads_sessions(initialized: &Value) -> bool {
    initialized["_meta"]["sessionRead"]["supported"] == true
}
