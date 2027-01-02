//! The agents this helper can start.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use jdesk_core::adapter::{Adapter, RUNTIME};
use jdesk_core::agent::{Agent, AgentCommand};
use jdesk_core::antigravity::AntigravityAgent;
use jdesk_core::api::AgentProblem;
use jdesk_core::claude::ClaudeAgent;
use jdesk_core::codex::CodexAgent;
use jdesk_core::record::Agent as AgentKind;
use jdesk_core::version::Version;
use jdesk_core::{antigravity, claude, codex};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::versions::Versions;
use crate::environment::Environment;

const ADAPTERS: [Adapter; 2] = [claude::ADAPTER, codex::ADAPTER];

pub struct Agents {
    /// The folder whose `node_modules` holds the adapters.
    adapters: Option<PathBuf>,
    /// A program that stands in for every agent, in a test.
    fake: Option<PathBuf>,
    versions: Versions,
}

/// An adapter and what is installed of it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct InstalledAdapter {
    pub package: String,
    /// `None` when the adapter is not installed.
    pub version: Option<String>,
    /// The version of the agent that the adapter was made for.
    #[serde(default)]
    pub tested_version: Option<String>,
}

/// An agent's program on this PC.
pub struct FoundAgent {
    pub path: PathBuf,
    /// `None` when the program does not tell it, and for an agent with no adapter.
    pub version: Option<Version>,
    pub problem: Option<AgentProblem>,
}

impl Agents {
    pub fn new(adapters: Option<PathBuf>, fake: Option<PathBuf>) -> Agents {
        Agents {
            adapters,
            fake,
            versions: Versions::default(),
        }
    }

    pub fn is_fake(&self) -> bool {
        self.fake.is_some()
    }

    /// Gives a new agent. It remembers what it hears, so each process of a chat needs one of its own.
    /// `session_file` is that of [`Environment::for_agent`].
    pub async fn find(
        &self,
        kind: AgentKind,
        environment: &Environment,
        session_file: &Path,
        may_probe: impl FnOnce() -> bool,
    ) -> Result<Arc<dyn Agent>, AgentProblem> {
        if let Some(program) = &self.fake {
            return Ok(new_agent(kind, fake_command(kind, program)));
        }
        let found = self
            .look_for(kind, environment, session_file, may_probe)
            .await;
        let found = found.ok_or_else(|| not_installed(kind))?;
        if let Some(problem) = found.problem {
            return Err(problem);
        }
        let adapters = self.adapters.as_deref().unwrap_or(Path::new(""));
        Ok(new_agent(kind, command_of(kind, adapters, &found.path)))
    }

    /// Looks for the agent that the user installed, and for what jdesk needs to run it. `None` when it is not there, and
    /// when a stand-in is used.
    pub async fn look_for(
        &self,
        kind: AgentKind,
        environment: &Environment,
        session_file: &Path,
        may_probe: impl FnOnce() -> bool,
    ) -> Option<FoundAgent> {
        if self.fake.is_some() {
            return None;
        }
        let path = environment.find_agent(program_of(kind))?;
        let Some(adapter) = adapter_of(kind) else {
            return Some(FoundAgent {
                path,
                version: None,
                problem: None,
            });
        };
        let variables = environment.for_agent(session_file);
        let version = self.versions.of(&path, &variables, may_probe).await;
        Some(FoundAgent {
            problem: self.problem_of(&adapter, version, environment),
            path,
            version,
        })
    }

    /// The version that a program prints. `None` when it does not tell it.
    pub async fn version_of(
        &self,
        program: &Path,
        environment: &Environment,
        session_file: &Path,
    ) -> Option<Version> {
        let variables = environment.for_agent(session_file);
        self.versions.of(program, &variables, || true).await
    }

    fn problem_of(
        &self,
        adapter: &Adapter,
        version: Option<Version>,
        environment: &Environment,
    ) -> Option<AgentProblem> {
        if environment.find_program(RUNTIME).is_none() {
            return Some(AgentProblem::NoNode);
        }
        let adapters = self.adapters.as_deref();
        let Some(adapters) = adapters.filter(|folder| adapter.program(folder).is_file()) else {
            return Some(AgentProblem::NoAdapter);
        };
        let needed = needed_version(adapter, adapters)?;
        (version? < needed).then(|| AgentProblem::TooOld {
            needed_version: needed.to_string(),
            update_command: adapter.update_command.to_string(),
        })
    }

    /// The version of the agent that its adapter was made for. `None` for an agent with no adapter.
    pub fn tested_version(&self, kind: AgentKind) -> Option<Version> {
        tested_version(&adapter_of(kind)?, self.adapters.as_ref()?)
    }

    pub fn installed_adapters(&self) -> Vec<InstalledAdapter> {
        let installed = |adapter: Adapter| {
            let folder = self.adapters.as_deref();
            let tested = folder.and_then(|folder| tested_version(&adapter, folder));
            InstalledAdapter {
                package: adapter.package.to_string(),
                version: folder.and_then(|folder| version_in(&adapter.folder(folder))),
                tested_version: tested.map(|version| version.to_string()),
            }
        };
        ADAPTERS.into_iter().map(installed).collect()
    }
}

/// Whether a chat's start tells the version of the agent, because it has no adapter.
pub fn tells_version_itself(kind: AgentKind) -> bool {
    adapter_of(kind).is_none()
}

fn not_installed(kind: AgentKind) -> AgentProblem {
    let install_command = match kind {
        AgentKind::Claude => claude::INSTALL_COMMAND,
        AgentKind::Codex => codex::INSTALL_COMMAND,
        AgentKind::Antigravity => antigravity::INSTALL_COMMAND,
    };
    AgentProblem::NotInstalled {
        install_command: install_command.to_string(),
    }
}

/// An agent that only reads lines. It need not be on this PC.
pub fn reader(kind: AgentKind) -> Arc<dyn Agent> {
    new_agent(kind, command_of(kind, Path::new(""), Path::new("")))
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

/// The name of the program that the user installs.
pub fn program_of(kind: AgentKind) -> &'static str {
    match kind {
        AgentKind::Claude => claude::PROGRAM,
        AgentKind::Codex => codex::PROGRAM,
        AgentKind::Antigravity => antigravity::PROGRAM,
    }
}

fn command_of(kind: AgentKind, adapters: &Path, agent: &Path) -> AgentCommand {
    match kind {
        AgentKind::Claude => claude::command(adapters, agent),
        AgentKind::Codex => codex::command(adapters, agent),
        AgentKind::Antigravity => antigravity::command(agent),
    }
}

/// The agent's own command with another program in it.
fn fake_command(kind: AgentKind, program: &Path) -> AgentCommand {
    AgentCommand {
        program: program.display().to_string(),
        arguments: vec![kind.name().to_string()],
        ..command_of(kind, Path::new(""), Path::new(""))
    }
}

fn needed_version(adapter: &Adapter, adapters: &Path) -> Option<Version> {
    let manifest = manifest_in(&adapter.folder(adapters))?;
    Version::find(manifest[adapter.needed_version_field].as_str()?)
}

fn tested_version(adapter: &Adapter, adapters: &Path) -> Option<Version> {
    let manifest = engine_manifest(adapter, adapters)?;
    // Claude's package is a library with a version of its own, which names the Claude Code it was made for.
    let version = manifest["claudeCodeVersion"].as_str();
    Version::find(version.or(manifest["version"].as_str())?)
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
    use std::os::unix::fs::symlink;

    use super::*;
    use crate::environment::Environment;
    use crate::test_program::write_program;

    /// Puts a new file in place of an old one, as an update does.
    fn write(file: &Path, text: &str) {
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        let new = file.with_extension("new");
        write_program(&new, text);
        fs::rename(new, file).unwrap();
    }

    /// Installs the Claude adapter as pnpm does: a link to a folder that has the engine beside it.
    fn install(adapters: &Path) {
        let store = adapters.join("store/claude/node_modules");
        let package = store.join(claude::ADAPTER.package);
        write(&package.join("dist/index.js"), "");
        write(
            &package.join("package.json"),
            r#"{ "version": "1.2.3", "minimumClaudeCodeVersion": "2.1.10" }"#,
        );
        let engine = store.join(claude::ADAPTER.engine);
        write(
            &engine.join("package.json"),
            r#"{ "version": "4.5.6", "claudeCodeVersion": "2.1.20" }"#,
        );
        let link = claude::ADAPTER.folder(adapters);
        fs::create_dir_all(link.parent().unwrap()).unwrap();
        symlink(package, link).unwrap();
    }

    fn write_claude(programs: &Path, version: &str) {
        let text = format!("#!/bin/sh\necho '{version} (Claude Code)'\n");
        write(&programs.join("claude"), &text);
    }

    struct Computer {
        folder: tempfile::TempDir,
        agents: Agents,
    }

    impl Computer {
        fn new() -> Computer {
            let folder = tempfile::tempdir().unwrap();
            let agents = Agents::new(Some(folder.path().join("adapters")), None);
            Computer { folder, agents }
        }

        fn programs(&self) -> PathBuf {
            self.folder.path().join("programs")
        }

        async fn problem(&self, kind: AgentKind) -> Option<AgentProblem> {
            let environment = Environment::with_path(&self.programs());
            let no_session = self.folder.path().join("windows.env");
            let found = self
                .agents
                .find(kind, &environment, &no_session, || true)
                .await;
            found.err()
        }
    }

    #[tokio::test]
    async fn names_the_part_that_an_agent_lacks_and_leaves_the_others_available() {
        let computer = Computer::new();
        let programs = computer.programs();
        for kind in AgentKind::ALL {
            assert_eq!(computer.problem(kind).await, Some(not_installed(kind)));
        }
        write_claude(&programs, "2.1.20");
        let problem = computer.problem(AgentKind::Claude).await;
        assert_eq!(problem, Some(AgentProblem::NoNode));
        write(&programs.join("node"), "");
        let problem = computer.problem(AgentKind::Claude).await;
        assert_eq!(problem, Some(AgentProblem::NoAdapter));
        install(&computer.folder.path().join("adapters"));
        assert_eq!(computer.problem(AgentKind::Claude).await, None);

        assert!(computer.problem(AgentKind::Antigravity).await.is_some());
        write(&programs.join("agy"), "");
        assert_eq!(computer.problem(AgentKind::Antigravity).await, None);
        assert!(computer.problem(AgentKind::Codex).await.is_some());
    }

    #[tokio::test]
    async fn an_old_agent_is_refused_until_it_is_updated() {
        let computer = Computer::new();
        let programs = computer.programs();
        install(&computer.folder.path().join("adapters"));
        write(&programs.join("node"), "");
        write_claude(&programs, "2.1.9");
        let too_old = AgentProblem::TooOld {
            needed_version: "2.1.10".to_string(),
            update_command: "claude update".to_string(),
        };
        assert_eq!(computer.problem(AgentKind::Claude).await, Some(too_old));

        for version in ["2.1.10", "2.1.21", "3.0.0", "of a kind that no one knows"] {
            write_claude(&programs, version);
            assert_eq!(computer.problem(AgentKind::Claude).await, None, "{version}");
        }
    }

    #[test]
    fn finds_the_tested_version_beside_the_adapters_real_folder() {
        let parent = tempfile::tempdir().unwrap();
        install(parent.path());
        let agents = Agents::new(Some(parent.path().to_path_buf()), None);
        let [claude, codex] = agents.installed_adapters().try_into().unwrap();
        assert_eq!(claude.version.as_deref(), Some("1.2.3"));
        assert_eq!(claude.tested_version.as_deref(), Some("2.1.20"));
        assert_eq!((codex.version, codex.tested_version), (None, None));
    }
}
