//! Watches the folders in which the agents put files for the user to look at, and keeps a version each time one
//! changes.
//!
//! Each chat has a folder of its own. After a change in one, the watcher waits until it is quiet and then looks
//! through the whole folder. So a change that no event told of is found with the next one, or at the next start.

use std::collections::{HashMap, HashSet};
use std::fs::{self, File, Metadata};
use std::io::Read;
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use jdesk_core::artefact::kind_of;
use jdesk_store::{DataFolder, FoundFile};
use notify::event::{AccessKind, AccessMode};
use notify::{Event, EventKind, RecommendedWatcher, RecursiveMode, Watcher};
use tokio::sync::mpsc::{self, UnboundedReceiver};
use tokio::time::Instant;

use crate::error::HelperError;
use crate::log::Log;
use crate::readers::Readers;
use crate::writer::Writer;

/// How long a folder has to be quiet before it is looked through, so that a file is whole by then.
const QUIET: Duration = Duration::from_millis(500);
/// How long a folder that is never quiet waits.
const LONGEST_WAIT: Duration = Duration::from_secs(5);
/// A larger file is no artefact. Each version is kept whole, and backed up.
const LARGEST_FILE: u64 = 50 * 1024 * 1024;
/// A folder with more files than this was filled with something else, such as packages.
const MOST_FILES: usize = 500;
const MOST_LEVELS: usize = 8;

pub struct ArtefactWatch {
    folder: PathBuf,
    writer: Writer,
    log: Arc<Log>,
    /// When each file last changed, by chat and path, as far as it has been looked at.
    known: HashMap<FileKey, i64>,
    /// The chats whose folder holds too much, so that the log says it once.
    warned: HashSet<String>,
    changes: UnboundedReceiver<Changed>,
    /// Dropping it ends the watch.
    _watcher: RecommendedWatcher,
}

/// A chat and a path in its folder.
type FileKey = (String, String);

/// What the file system told of.
enum Changed {
    Chat(String),
    /// Some events were lost.
    Anything,
}

/// A chat whose folder will be looked through.
struct Waiting {
    since: Instant,
    last_change: Instant,
}

impl Waiting {
    fn due_at(&self) -> Instant {
        (self.last_change + QUIET).min(self.since + LONGEST_WAIT)
    }
}

impl ArtefactWatch {
    /// Starts to watch. `run` then keeps the versions.
    pub async fn start(
        data: &DataFolder,
        readers: &Readers,
        writer: Writer,
        log: Arc<Log>,
    ) -> Result<ArtefactWatch, HelperError> {
        // The events name real paths.
        let folder = data.artefacts();
        let folder = folder
            .canonicalize()
            .map_err(HelperError::io("find", &folder))?;
        let (tell, changes) = mpsc::unbounded_channel();
        let root = folder.clone();
        let on_event = move |event: Result<Event, notify::Error>| {
            for changed in chats_of_event(&root, event) {
                // Fails only when the helper stops.
                let _ = tell.send(changed);
            }
        };
        let mut watcher = notify::recommended_watcher(on_event).map_err(HelperError::Watch)?;
        watcher
            .watch(&folder, RecursiveMode::Recursive)
            .map_err(HelperError::Watch)?;
        Ok(ArtefactWatch {
            known: readers.read(|reader| reader.newest_versions()).await?,
            folder,
            writer,
            log,
            warned: HashSet::new(),
            changes,
            _watcher: watcher,
        })
    }

    /// Runs until the helper stops. The first look is for what changed while no helper ran.
    pub async fn run(mut self) {
        let mut waiting: HashMap<String, Waiting> = HashMap::new();
        for chat_id in self.chats() {
            self.look(&chat_id).await;
        }
        loop {
            let next = waiting.values().map(Waiting::due_at).min();
            let changed = tokio::select! {
                changed = self.changes.recv() => match changed {
                    Some(changed) => changed,
                    None => return,
                },
                () = tokio::time::sleep_until(next.unwrap_or_else(Instant::now)), if next.is_some() => {
                    let now = Instant::now();
                    let due = waiting.extract_if(|_, waiting| waiting.due_at() <= now);
                    let due: Vec<String> = due.map(|(chat_id, _)| chat_id).collect();
                    for chat_id in due {
                        self.look(&chat_id).await;
                    }
                    continue;
                }
            };
            let chats = match changed {
                Changed::Chat(chat_id) => vec![chat_id],
                Changed::Anything => self.chats(),
            };
            let now = Instant::now();
            for chat_id in chats {
                let new = Waiting {
                    since: now,
                    last_change: now,
                };
                waiting.entry(chat_id).or_insert(new).last_change = now;
            }
        }
    }

    /// The chats that have a folder.
    fn chats(&self) -> Vec<String> {
        let entries = fs::read_dir(&self.folder).into_iter().flatten().flatten();
        entries
            .filter_map(|entry| entry.file_name().into_string().ok())
            .collect()
    }

    /// Looks through a chat's folder and keeps each file that is new or has changed.
    async fn look(&mut self, chat_id: &str) {
        let known = std::mem::take(&mut self.known);
        let search = Search {
            root: self.folder.join(chat_id),
            chat_id: chat_id.to_string(),
            known,
            found: Vec::new(),
            count: 0,
            is_cut_short: false,
        };
        let search = match tokio::task::spawn_blocking(move || search.run()).await {
            Ok(search) => search,
            Err(error) => {
                let log = &self.log;
                log.failure("could not look for artefacts", &error);
                return;
            }
        };
        self.known = search.known;
        if search.is_cut_short && self.warned.insert(chat_id.to_string()) {
            self.log.warn(&format!(
                "the artefacts folder of chat {chat_id} holds a file that is too large or more than {MOST_FILES} files, and not all are kept"
            ));
        }
        for file in search.found {
            if let Err(error) = self.writer.keep_version(file).await {
                let log = &self.log;
                log.failure(
                    &format!("could not keep an artefact of chat {chat_id}"),
                    &error,
                );
            }
        }
    }
}

/// The chats that an event is about. The path of a file starts with the folder of its chat.
fn chats_of_event(root: &Path, event: Result<Event, notify::Error>) -> Vec<Changed> {
    let Ok(event) = event else {
        return vec![Changed::Anything];
    };
    if event.need_rescan() {
        return vec![Changed::Anything];
    }
    // A look through the folder opens files too, and must not lead to another.
    let is_read = matches!(event.kind, EventKind::Access(kind) if kind != AccessKind::Close(AccessMode::Write));
    if is_read {
        return Vec::new();
    }
    let mut chats = Vec::new();
    for path in &event.paths {
        let inside = path.strip_prefix(root).ok();
        let first = inside.and_then(|path| path.iter().next());
        if let Some(chat_id) = first.and_then(|name| name.to_str()) {
            chats.push(Changed::Chat(chat_id.to_string()));
        }
    }
    chats
}

/// One look through a chat's folder.
struct Search {
    root: PathBuf,
    chat_id: String,
    known: HashMap<FileKey, i64>,
    found: Vec<FoundFile>,
    count: usize,
    is_cut_short: bool,
}

impl Search {
    fn run(mut self) -> Search {
        self.search_folder("", MOST_LEVELS);
        self
    }

    /// Links are passed over, because one may lead out of the folder. So are hidden files, and a name that is not text.
    fn search_folder(&mut self, prefix: &str, levels: usize) {
        let entries = fs::read_dir(self.root.join(prefix));
        for entry in entries.into_iter().flatten().flatten() {
            let (Ok(name), Ok(kind)) = (entry.file_name().into_string(), entry.file_type()) else {
                continue;
            };
            if name.starts_with('.') {
                continue;
            }
            let path = format!("{prefix}{name}");
            if kind.is_dir() && levels > 1 {
                self.search_folder(&format!("{path}/"), levels - 1);
            } else if kind.is_file() {
                self.count += 1;
                if self.count > MOST_FILES {
                    self.is_cut_short = true;
                    return;
                }
                self.look_at_file(path);
            }
        }
    }

    fn look_at_file(&mut self, path: String) {
        let file = self.root.join(&path);
        let Ok(metadata) = fs::symlink_metadata(&file) else {
            return;
        };
        let changed_at = changed_at(&metadata);
        let key = (self.chat_id.clone(), path.clone());
        if self.known.get(&key) == Some(&changed_at) {
            return;
        }
        if metadata.len() > LARGEST_FILE {
            self.is_cut_short = true;
            return;
        }
        let Some(bytes) = read(&file, &metadata) else {
            return;
        };
        self.known.insert(key, changed_at);
        self.found.push(FoundFile {
            chat_id: self.chat_id.clone(),
            kind: kind_of(&path, &bytes),
            path,
            bytes,
            changed_at,
        });
    }
}

/// Reads the file that `metadata` is of. `None` when another one has taken its place, such as a link.
fn read(path: &Path, metadata: &Metadata) -> Option<Vec<u8>> {
    let file = File::open(path).ok()?;
    let opened = file.metadata().ok()?;
    if (opened.dev(), opened.ino()) != (metadata.dev(), metadata.ino()) {
        return None;
    }
    let mut bytes = Vec::new();
    file.take(LARGEST_FILE).read_to_end(&mut bytes).ok()?;
    Some(bytes)
}

/// When the file's content, name or mode last changed, in UTC milliseconds. A program can set the other time that a file
/// has to anything, as when it unpacks an archive.
fn changed_at(metadata: &Metadata) -> i64 {
    metadata.ctime() * 1000 + metadata.ctime_nsec() / 1_000_000
}

#[cfg(test)]
mod tests {
    use std::os::unix::fs::symlink;

    use super::*;

    fn look(root: &Path, known: HashMap<FileKey, i64>) -> Search {
        let search = Search {
            root: root.to_path_buf(),
            chat_id: "chat".to_string(),
            known,
            found: Vec::new(),
            count: 0,
            is_cut_short: false,
        };
        search.run()
    }

    fn paths(search: &Search) -> Vec<&str> {
        let mut paths: Vec<&str> = search.found.iter().map(|file| file.path.as_str()).collect();
        paths.sort_unstable();
        paths
    }

    #[test]
    fn a_link_and_a_hidden_file_are_passed_over_and_a_hostile_name_is_only_a_name() {
        let parent = tempfile::tempdir().unwrap();
        let root = parent.path().join("chat");
        fs::create_dir_all(root.join("charts")).unwrap();
        fs::create_dir(root.join(".hidden")).unwrap();
        fs::write(parent.path().join("secret.txt"), "secret").unwrap();
        let hostile = "<img src=x onerror=alert(1)>\n.html";
        for name in [
            "a.md",
            "charts/a.txt",
            hostile,
            ".b.md.swp",
            ".hidden/c.txt",
        ] {
            fs::write(root.join(name), name).unwrap();
        }
        symlink("../secret.txt", root.join("link.txt")).unwrap();
        symlink("..", root.join("up")).unwrap();

        let first = look(&root, HashMap::new());
        assert_eq!(paths(&first), [hostile, "a.md", "charts/a.txt"]);
        assert!(!first.is_cut_short);
        assert_eq!(paths(&look(&root, first.known)), Vec::<&str>::new());
    }

    #[test]
    fn a_folder_with_too_much_in_it_is_cut_short() {
        let parent = tempfile::tempdir().unwrap();
        for number in 0..=MOST_FILES {
            fs::write(parent.path().join(number.to_string()), "").unwrap();
        }
        let search = look(parent.path(), HashMap::new());
        assert_eq!(
            (search.found.len(), search.is_cut_short),
            (MOST_FILES, true)
        );

        let parent = tempfile::tempdir().unwrap();
        let large = File::create(parent.path().join("large")).unwrap();
        large.set_len(LARGEST_FILE + 1).unwrap();
        let search = look(parent.path(), HashMap::new());
        assert_eq!((search.found.len(), search.is_cut_short), (0, true));
    }
}
