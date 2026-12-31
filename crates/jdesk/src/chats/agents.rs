//! The agents this helper can start.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use jdesk_core::adapter::{Adapter, RUNTIME};
use jdesk_core::agent::{Agent, AgentCommand};
use jdesk_core::antigravity::AntigravityAgent;
use jdesk_core::claude::ClaudeAgent;
use jdesk_core::codex::CodexAgent;
use jdesk_core::record::Agent as AgentKind;
use jdesk_core::{antigravity, claude, codex};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::environment::Environment;

const ADAPTERS: [Adapter; 2] = [claude::ADAPTER, codex::ADAPTER];

pub struct Agents {
    /// The folder whose `node_modules` holds the adapters.
    pub adapters: Option<PathBuf>,
    /// A program that stands in for every agent, in a test.
    pub fake: Option<PathBuf>,
}

/// An adapter and what is installed of it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct InstalledAdapter {
    pub package: String,
    /// `None` when the adapter is not installed.
    pub version: Option<String>,
    pub engine_version: Option<String>,
}

impl Agents {
    /// Gives a new agent. It remembers what it hears, so each process of a chat needs one of its own.
    /// `None` when the agent's program or adapter is not on this PC.
    pub fn find(&self, kind: AgentKind, environment: &Environment) -> Option<Arc<dyn Agent>> {
        let command = match &self.fake {
            Some(program) => fake_command(kind, program),
            None => self.real_command(kind, environment)?,
        };
        Some(new_agent(kind, command))
    }

    fn real_command(&self, kind: AgentKind, environment: &Environment) -> Option<AgentCommand> {
        let Some(adapter) = adapter_of(kind) else {
            environment.find_program(antigravity::PROGRAM)?;
            return Some(antigravity::command());
        };
        environment.find_program(RUNTIME)?;
        let adapters = self.adapters.as_ref()?;
        let is_installed = adapter.program(adapters).is_file();
        is_installed.then(|| command_of(kind, adapters))
    }

    /// The version of the engine that the agent's adapter carries. `None` for an agent with no adapter.
    pub fn engine_version(&self, kind: AgentKind) -> Option<String> {
        engine_version(&adapter_of(kind)?, self.adapters.as_ref()?)
    }

    /// The version of the agent itself, for one that comes with an adapter.
    pub fn version(&self, kind: AgentKind) -> Option<String> {
        let manifest = engine_manifest(&adapter_of(kind)?, self.adapters.as_ref()?)?;
        // Claude's engine is a library with a version of its own, which names the Claude Code in it.
        let version = manifest["claudeCodeVersion"].as_str();
        version.or(manifest["version"].as_str()).map(str::to_string)
    }

    pub fn installed_adapters(&self) -> Vec<InstalledAdapter> {
        let installed = |adapter: Adapter| {
            let folder = self.adapters.as_deref();
            InstalledAdapter {
                package: adapter.package.to_string(),
                version: folder.and_then(|folder| version_in(&adapter.folder(folder))),
                engine_version: folder.and_then(|folder| engine_version(&adapter, folder)),
            }
        };
        ADAPTERS.into_iter().map(installed).collect()
    }
}

/// An agent that only reads lines. It need not be on this PC.
pub fn reader(kind: AgentKind) -> Arc<dyn Agent> {
    new_agent(kind, command_of(kind, Path::new("")))
}

fn new_agent(kind: AgentKind, command: AgentCommand) -> Arc<dyn Agent> {
    match kind {
        AgentKind::Claude => Arc::new(ClaudeAgent::new(command)),
        AgentKind::Codex => Arc::new(CodexAgent::new(command)),
        AgentKind::Antigravity => Arc::new(AntigravityAgent::new(command)),
    }
}

fn adapter_of(kind: AgentKind) -> Option<Adapter> {
    match kind {
        AgentKind::Claude => Some(claude::ADAPTER),
        AgentKind::Codex => Some(codex::ADAPTER),
        AgentKind::Antigravity => None,
    }
}

fn command_of(kind: AgentKind, adapters: &Path) -> AgentCommand {
    match kind {
        AgentKind::Claude => claude::command(adapters),
        AgentKind::Codex => codex::command(adapters),
        AgentKind::Antigravity => antigravity::command(),
    }
}

/// The agent's own command with another program in it.
fn fake_command(kind: AgentKind, program: &Path) -> AgentCommand {
    AgentCommand {
        program: program.display().to_string(),
        arguments: vec![kind.name().to_string()],
        ..command_of(kind, Path::new(""))
    }
}

fn engine_version(adapter: &Adapter, adapters: &Path) -> Option<String> {
    let manifest = engine_manifest(adapter, adapters)?;
    manifest["version"].as_str().map(str::to_string)
}

/// Looks for the engine where Node would: in the `node_modules` of each folder above the adapter's real one.
fn engine_manifest(adapter: &Adapter, adapters: &Path) -> Option<Value> {
    let folder = adapter.folder(adapters).canonicalize().ok()?;
    folder
        .ancestors()
        .find_map(|place| manifest_in(&place.join("node_modules").join(adapter.engine)))
}

/// The version in the `package.json` of an installed package.
fn version_in(package: &Path) -> Option<String> {
    manifest_in(package)?["version"]
        .as_str()
        .map(str::to_string)
}

fn manifest_in(package: &Path) -> Option<Value> {
    let text = fs::read_to_string(package.join("package.json")).ok()?;
    serde_json::from_str(&text).ok()
}

#[cfg(test)]
mod tests {
    use std::os::unix::fs::{PermissionsExt, symlink};

    use super::*;
    use crate::environment::Environment;

    fn write(file: &Path, text: &str) {
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        fs::write(file, text).unwrap();
        fs::set_permissions(file, fs::Permissions::from_mode(0o755)).unwrap();
    }

    /// Installs the Claude adapter as pnpm does: a link to a folder that has the engine beside it.
    fn install(adapters: &Path) {
        let store = adapters.join("store/claude/node_modules");
        let package = store.join(claude::ADAPTER.package);
        write(&package.join("dist/index.js"), "");
        write(&package.join("package.json"), r#"{ "version": "1.2.3" }"#);
        let engine = store.join(claude::ADAPTER.engine);
        write(
            &engine.join("package.json"),
            r#"{ "version": "4.5.6", "claudeCodeVersion": "7.8.9" }"#,
        );
        let link = claude::ADAPTER.folder(adapters);
        fs::create_dir_all(link.parent().unwrap()).unwrap();
        symlink(package, link).unwrap();
    }

    #[test]
    fn an_agent_with_a_part_missing_leaves_the_others_available() {
        let parent = tempfile::tempdir().unwrap();
        let programs = parent.path().join("programs");
        let adapters = parent.path().join("adapters");
        let agents = Agents {
            adapters: Some(adapters.clone()),
            fake: None,
        };
        let available = || {
            let environment = Environment::with_path(&programs);
            AgentKind::ALL.map(|kind| agents.find(kind, &environment).is_some())
        };
        assert_eq!(available(), [false, false, false]);
        install(&adapters);
        assert_eq!(available(), [false, false, false]);
        write(&programs.join("node"), "");
        assert_eq!(available(), [true, false, false]);
        write(&programs.join("agy"), "");
        assert_eq!(available(), [true, false, true]);
    }

    #[test]
    fn finds_the_engine_beside_the_adapters_real_folder() {
        let parent = tempfile::tempdir().unwrap();
        install(parent.path());
        let agents = Agents {
            adapters: Some(parent.path().to_path_buf()),
            fake: None,
        };
        let [claude, codex] = agents.installed_adapters().try_into().unwrap();
        assert_eq!(claude.version.as_deref(), Some("1.2.3"));
        assert_eq!(claude.engine_version.as_deref(), Some("4.5.6"));
        assert_eq!(agents.version(AgentKind::Claude).as_deref(), Some("7.8.9"));
        assert_eq!((codex.version, codex.engine_version), (None, None));
    }
}
