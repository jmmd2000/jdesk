//! What the adapters for Claude and Codex have in common. Both are npm packages that `node` runs.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde_json::{Value, json};

use crate::agent::AgentCommand;

/// The program that runs an adapter.
pub const RUNTIME: &str = "node";

/// An adapter, by the names of its npm packages.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Adapter {
    pub package: &'static str,
    /// The package with the engine that the adapter carries.
    pub engine: &'static str,
}

impl Adapter {
    /// The adapter's own folder. `adapters` is the folder whose `node_modules` holds it.
    pub fn folder(&self, adapters: &Path) -> PathBuf {
        adapters.join("node_modules").join(self.package)
    }

    /// The file that `node` runs.
    pub fn program(&self, adapters: &Path) -> PathBuf {
        self.folder(adapters).join("dist/index.js")
    }

    pub fn command(&self, adapters: &Path, environment: BTreeMap<String, String>) -> AgentCommand {
        AgentCommand {
            program: RUNTIME.to_string(),
            arguments: vec![self.program(adapters).display().to_string()],
            environment,
        }
    }
}

/// Adds the cursors with which an adapter reads on in a chat from where the last read stopped.
pub fn with_cursors(mut capabilities: Value) -> Value {
    capabilities["session"] = json!({ "cursors": {} });
    capabilities
}
