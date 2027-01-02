//! What the adapters for Claude and Codex have in common. Both are npm packages that `node` runs.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde_json::{Value, json};

use crate::agent::AgentCommand;

/// The program that runs an adapter.
pub const RUNTIME: &str = "node";

/// An adapter, and how it runs the agent that the user installed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Adapter {
    /// The name of its npm package.
    pub package: &'static str,
    /// The npm package that names the version of the agent the adapter was made for.
    pub engine: &'static str,
    /// The variable with the path of the agent's program.
    pub program_variable: &'static str,
    /// The field of the adapter's `package.json` with the oldest version of the agent it takes.
    pub needed_version_field: &'static str,
    /// What updates the agent, to run in a terminal.
    pub update_command: &'static str,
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

    /// `agent` is the program of the agent that the adapter runs.
    pub fn command(
        &self,
        adapters: &Path,
        agent: &Path,
        mut environment: BTreeMap<String, String>,
    ) -> AgentCommand {
        let variable = self.program_variable.to_string();
        environment.insert(variable, agent.display().to_string());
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

/// Opts into AIR model profiles and, when requested, recommended values in session options.
pub fn with_effort_profiles(mut capabilities: Value, requested: &[&str]) -> Value {
    capabilities["_meta"]["jetbrains"]["air"] = json!({
        "version": 1,
        "capabilities": requested,
    });
    capabilities
}
