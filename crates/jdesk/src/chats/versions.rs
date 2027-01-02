//! Asks the program of an agent for its version, once for each program that is put in place.

use std::collections::HashMap;
use std::fs;
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::{Mutex, PoisonError};
use std::time::Duration;

use jdesk_core::version::Version;
use tokio::process::Command;
use tokio::time::timeout;

const LIMIT: Duration = Duration::from_secs(5);

/// The versions that were told, by the path of the program.
#[derive(Default)]
pub struct Versions {
    told: Mutex<HashMap<PathBuf, Told>>,
}

struct Told {
    file: FileMark,
    version: Version,
}

/// Tells one file from another that replaced it. The time is that of the last change to the file or its place, because
/// npm gives every file of a package the same time of writing.
#[derive(Debug, Clone, PartialEq, Eq)]
struct FileMark {
    device: u64,
    inode: u64,
    changed_at: (i64, i64),
}

impl Versions {
    /// `None` when the program does not tell it.
    pub async fn of(
        &self,
        program: &Path,
        environment: &HashMap<String, String>,
        may_probe: impl FnOnce() -> bool,
    ) -> Option<Version> {
        let file = mark(program)?;
        if let Some(version) = self.known(program, &file) {
            return Some(version);
        }
        if !may_probe() {
            return None;
        }
        let version = ask(program, environment).await?;
        let mut told = self.told.lock().unwrap_or_else(PoisonError::into_inner);
        told.insert(program.to_path_buf(), Told { file, version });
        Some(version)
    }

    fn known(&self, program: &Path, file: &FileMark) -> Option<Version> {
        let told = self.told.lock().unwrap_or_else(PoisonError::into_inner);
        let told = told.get(program).filter(|told| told.file == *file);
        told.map(|told| told.version)
    }
}

/// Follows a link, so an update that only moves the link is seen.
fn mark(program: &Path) -> Option<FileMark> {
    let metadata = fs::metadata(program).ok()?;
    Some(FileMark {
        device: metadata.dev(),
        inode: metadata.ino(),
        changed_at: (metadata.ctime(), metadata.ctime_nsec()),
    })
}

async fn ask(program: &Path, environment: &HashMap<String, String>) -> Option<Version> {
    let run = Command::new(program)
        .arg("--version")
        .env_clear()
        .envs(environment)
        .current_dir("/")
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .kill_on_drop(true)
        .output();
    let output = timeout(LIMIT, run).await.ok()?.ok()?;
    Version::find(&String::from_utf8_lossy(&output.stdout))
}
