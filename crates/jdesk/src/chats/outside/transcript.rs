//! Metadata of the files that Claude can read for an outside session.

use std::collections::BTreeMap;
use std::fs::{self, Metadata};
use std::io::ErrorKind;
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};

use jdesk_core::record::{Agent, OutsideSession};

use super::super::Services;

const MOST_SIDECAR_PATHS: usize = 20_000;

#[derive(Debug, PartialEq, Eq)]
pub struct Transcript(BTreeMap<PathBuf, FileMark>);

#[derive(Debug, PartialEq, Eq)]
struct FileMark {
    device: u64,
    inode: u64,
    length: u64,
    modified: (i64, i64),
    changed: (i64, i64),
}

impl Transcript {
    /// Gives no mark when the adapter's input cannot be identified from metadata.
    pub async fn of(services: &Services, session: &OutsideSession) -> Option<Self> {
        if session.agent != Agent::Claude || !is_session_id(&session.session_id) {
            return None;
        }
        let environment = services.environment();
        let projects = match environment.variables().get("CLAUDE_CONFIG_DIR") {
            Some(folder) => PathBuf::from(folder),
            None => environment.home()?.join(".claude"),
        }
        .join("projects");
        // The adapter normalises the path to NFC.
        if !projects.is_absolute() || !projects.to_str()?.is_ascii() {
            return None;
        }
        let session_id = session.session_id.clone();
        tokio::task::spawn_blocking(move || snapshot(&projects, &session_id))
            .await
            .ok()?
    }
}

fn is_session_id(id: &str) -> bool {
    id.len() == 36
        && id.bytes().enumerate().all(|(index, byte)| match index {
            8 | 13 | 18 | 23 => byte == b'-',
            _ => byte.is_ascii_hexdigit(),
        })
}

fn snapshot(projects: &Path, session_id: &str) -> Option<Transcript> {
    let name = format!("{session_id}.jsonl");
    let mut transcript = None;
    for project in fs::read_dir(projects).ok()? {
        let project = project.ok()?.path();
        let path = project.join(&name);
        let info = match fs::symlink_metadata(&path) {
            Ok(info) => info,
            Err(error)
                if matches!(error.kind(), ErrorKind::NotFound | ErrorKind::NotADirectory) =>
            {
                continue;
            }
            Err(_) => return None,
        };
        if transcript.is_some() || !info.is_file() || info.len() == 0 || info.ctime_nsec() == 0 {
            return None;
        }
        transcript = Some((project, path, FileMark::of(&info)));
    }
    let (project, path, root) = transcript?;
    let mut files = BTreeMap::from([(path, root)]);
    let sidecars = project.join(session_id);
    match fs::symlink_metadata(&sidecars) {
        Ok(info) if info.is_dir() => mark_tree(sidecars, info, &mut files)?,
        Err(error) if error.kind() == ErrorKind::NotFound => {}
        _ => return None,
    }
    Some(Transcript(files))
}

fn mark_tree(path: PathBuf, info: Metadata, files: &mut BTreeMap<PathBuf, FileMark>) -> Option<()> {
    if files.len() == MOST_SIDECAR_PATHS || !(info.is_file() || info.is_dir()) {
        return None;
    }
    let directory = info.is_dir();
    files.insert(path.clone(), FileMark::of(&info));
    if directory {
        for entry in fs::read_dir(&path).ok()? {
            let path = entry.ok()?.path();
            let info = fs::symlink_metadata(&path).ok()?;
            mark_tree(path, info, files)?;
        }
    }
    Some(())
}

impl FileMark {
    fn of(info: &Metadata) -> Self {
        Self {
            device: info.dev(),
            inode: info.ino(),
            length: info.len(),
            modified: (info.mtime(), info.mtime_nsec()),
            changed: (info.ctime(), info.ctime_nsec()),
        }
    }
}
