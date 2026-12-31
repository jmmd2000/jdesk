//! Asks before an agent starts in a folder that would make it run something by itself.
//!
//! An agent may start a folder's hooks and MCP servers without asking. So a chat starts only when the folder has none,
//! or when the user has allowed the exact list it has now.

use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use jdesk_core::agent::Agent;
use jdesk_core::trust::{FolderRun, RunKind};
use sha2::{Digest, Sha256};

use crate::error::HelperError;
use crate::random::hexadecimal;
use crate::readers::Readers;
use crate::writer::Writer;

/// A larger file is not read. Its place in the list says so.
const LARGEST_FILE: u64 = 1024 * 1024;
const UNREADABLE: &str = "(This file can't be read)";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Inspection {
    pub runs: Vec<FolderRun>,
    /// A hash of `runs`, which stands for exactly this list.
    pub listed: String,
}

pub struct Trust {
    readers: Arc<Readers>,
    writer: Writer,
    /// The user's home folder.
    home: Option<PathBuf>,
}

impl Trust {
    pub fn new(readers: Arc<Readers>, writer: Writer, home: Option<PathBuf>) -> Trust {
        Trust {
            readers,
            writer,
            home: home.and_then(|home| home.canonicalize().ok()),
        }
    }

    /// Lists what the folder would make the agent run.
    pub async fn inspect(
        &self,
        agent: Arc<dyn Agent>,
        folder: &Path,
    ) -> Result<Inspection, HelperError> {
        let folder = folder.to_path_buf();
        let home = self.home.clone();
        tokio::task::spawn_blocking(move || inspect(agent.as_ref(), &folder, home.as_deref()))
            .await
            .map_err(HelperError::Task)
    }

    /// Allows the list with this hash. Gives false when the folder has another list by now.
    pub async fn allow(
        &self,
        agent: Arc<dyn Agent>,
        folder: &Path,
        listed: &str,
    ) -> Result<bool, HelperError> {
        let kind = agent.kind();
        if self.inspect(agent, folder).await?.listed != listed {
            return Ok(false);
        }
        self.writer
            .trust_folder(real_path(folder), kind, listed.to_string())
            .await?;
        Ok(true)
    }

    /// Whether an agent may start in the folder now.
    pub async fn allows(&self, agent: Arc<dyn Agent>, folder: &Path) -> Result<bool, HelperError> {
        let kind = agent.kind();
        let now = self.inspect(agent, folder).await?;
        if now.runs.is_empty() {
            return Ok(true);
        }
        let folder = real_path(folder);
        let allowed = self
            .readers
            .read(move |reader| reader.trusted_list(&folder, kind))
            .await?;
        Ok(allowed == Some(now.listed))
    }
}

/// One folder can have more than one path, through links.
fn real_path(folder: &Path) -> String {
    let real = folder.canonicalize();
    real.as_deref().unwrap_or(folder).display().to_string()
}

fn inspect(agent: &dyn Agent, folder: &Path, home: Option<&Path>) -> Inspection {
    let mut runs = Vec::new();
    for (place, prefix) in places(folder) {
        for file in agent.trust_files() {
            if Some(place.as_path()) == home && is_in_settings_folder(file) {
                continue;
            }
            let name = format!("{prefix}{file}");
            match read(&place.join(file)) {
                FileText::None => {}
                FileText::Text(text) => match agent.folder_runs(&text) {
                    Some(found) => runs.extend(found.into_iter().map(|(kind, runs)| FolderRun {
                        kind,
                        runs,
                        file: name.clone(),
                    })),
                    None => runs.push(unreadable(name)),
                },
                FileText::Unreadable => runs.push(unreadable(name)),
            }
        }
    }
    let text = serde_json::to_string(&runs).unwrap_or_default();
    Inspection {
        listed: hexadecimal(&Sha256::digest(text)),
        runs,
    }
}

/// Whether the file is in a folder such as `.claude`. In the home folder that one holds the user's own settings, which
/// every chat loads. The home folder can be a git repo, and then it is looked at for each chat below it.
fn is_in_settings_folder(file: &str) -> bool {
    file.contains('/')
}

/// The folder, and in a git repo each folder above it up to the repo's own, because an agent looks there too.
/// Each comes with its path from the folder.
pub fn places(folder: &Path) -> Vec<(PathBuf, String)> {
    let real = folder.canonicalize();
    let folder = real.as_deref().unwrap_or(folder);
    let depth = folder
        .ancestors()
        .position(|place| place.join(".git").exists())
        .unwrap_or(0);
    folder
        .ancestors()
        .take(depth + 1)
        .enumerate()
        .map(|(up, place)| (place.to_path_buf(), "../".repeat(up)))
        .collect()
}

/// What can't be read may still run, so it counts as something to ask about.
fn unreadable(file: String) -> FolderRun {
    FolderRun {
        kind: RunKind::Hook,
        runs: UNREADABLE.to_string(),
        file,
    }
}

enum FileText {
    None,
    Text(String),
    Unreadable,
}

fn read(file: &Path) -> FileText {
    let metadata = match fs::metadata(file) {
        Ok(metadata) => metadata,
        Err(error) if matches!(error.kind(), ErrorKind::NotFound | ErrorKind::NotADirectory) => {
            return FileText::None;
        }
        Err(_) => return FileText::Unreadable,
    };
    // Reading a pipe would never end.
    if !metadata.is_file() || metadata.len() > LARGEST_FILE {
        return FileText::Unreadable;
    }
    fs::read_to_string(file).map_or(FileText::Unreadable, FileText::Text)
}

#[cfg(test)]
mod tests {
    use jdesk_core::claude::{self, ClaudeAgent};

    use super::*;

    const HOOKS: &str = r#"{ "hooks": { "Stop": [{ "hooks": [{ "command": "sh stop.sh" }] }] } }"#;

    fn agent() -> ClaudeAgent {
        ClaudeAgent::new(claude::command(
            Path::new("/opt/adapters"),
            Path::new("/opt/claude"),
        ))
    }

    fn found(folder: &Path) -> Vec<(String, String)> {
        let runs = inspect(&agent(), folder, None).runs;
        runs.into_iter().map(|run| (run.file, run.runs)).collect()
    }

    fn pair(file: &str, runs: &str) -> (String, String) {
        (file.to_string(), runs.to_string())
    }

    #[test]
    fn a_file_that_can_not_be_read_counts_as_something_to_run() {
        let parent = tempfile::tempdir().unwrap();
        let file = parent.path().join(".mcp.json");
        assert_eq!(found(parent.path()), []);

        fs::write(&file, "{ \"hooks\": ").unwrap();
        assert_eq!(found(parent.path()), [pair(".mcp.json", UNREADABLE)]);
        fs::write(&file, vec![b' '; LARGEST_FILE as usize + 1]).unwrap();
        assert_eq!(found(parent.path()), [pair(".mcp.json", UNREADABLE)]);
        fs::remove_file(&file).unwrap();
        fs::create_dir(&file).unwrap();
        assert_eq!(found(parent.path()), [pair(".mcp.json", UNREADABLE)]);
    }

    #[test]
    fn a_folder_inside_a_repo_answers_for_the_repo_too() {
        let parent = tempfile::tempdir().unwrap();
        let repo = parent.path().join("repo");
        let inside = repo.join("a/b");
        fs::create_dir_all(&inside).unwrap();
        fs::create_dir(repo.join(".git")).unwrap();
        fs::write(repo.join(".mcp.json"), HOOKS).unwrap();
        // Outside the repo, so it does not count.
        fs::write(parent.path().join(".mcp.json"), HOOKS).unwrap();
        assert_eq!(found(&inside), [pair("../../.mcp.json", "sh stop.sh")]);
        assert_eq!(found(&repo), [pair(".mcp.json", "sh stop.sh")]);
    }

    #[test]
    fn the_users_own_settings_are_not_those_of_a_folder() {
        let home = tempfile::tempdir().unwrap();
        let home = home.path().canonicalize().unwrap();
        let work = home.join("work");
        for place in [&home, &work] {
            fs::create_dir_all(place.join(".claude")).unwrap();
            fs::write(place.join(".claude/settings.json"), HOOKS).unwrap();
            fs::write(place.join(".mcp.json"), HOOKS).unwrap();
        }
        fs::create_dir(home.join(".git")).unwrap();
        let runs = inspect(&agent(), &work, Some(&home)).runs;
        let files: Vec<&str> = runs.iter().map(|run| run.file.as_str()).collect();
        assert_eq!(
            files,
            [".claude/settings.json", ".mcp.json", "../.mcp.json"]
        );
    }
}
