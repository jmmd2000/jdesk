//! Large content, kept in files that are named by their hash.
//!
//! A file is in place before the row that names it is saved. The sweep is the only thing that deletes one.

use std::collections::HashSet;
use std::fs::{self, File, OpenOptions};
use std::io::{self, Read, Write};
use std::os::unix::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::{Duration, SystemTime};

use jdesk_core::record::{Row, Table};
use rusqlite::{Connection, Params, Transaction, TransactionBehavior};
use sha2::{Digest, Sha256};

use crate::folders::create_private_folder;
use crate::tables::read_rows;
use crate::write::change_number;
use crate::{DataFolder, Database, StopSign, StoreError};

/// The most bytes of a tool call's input or output that its row holds. It is also the length of a preview.
pub(crate) const LARGEST_FIELD: usize = 4 * 1024;

/// The most bytes of a message that its row holds.
pub(crate) const LARGEST_MESSAGE: usize = 256 * 1024;

/// How long a file that no row names is left alone. The row that will name it may not be saved yet.
const YOUNG: Duration = Duration::from_secs(60 * 60);

/// How long an upload that no row names is left alone. It may belong to a prompt that is still being written.
const YOUNG_UPLOAD_MILLISECONDS: i64 = 24 * 60 * 60 * 1000;

/// Every hash that a row names. `named_hashes` gives the same for one row.
pub(crate) const NAMED_HASHES: &str = "
    SELECT content_hash FROM message WHERE content_hash IS NOT NULL
    UNION SELECT value ->> 'hash' FROM message, json_each(message.attachments)
    UNION SELECT input_hash FROM tool_call WHERE input_hash IS NOT NULL
    UNION SELECT output_hash FROM tool_call WHERE output_hash IS NOT NULL
    UNION SELECT value FROM tool_call, json_each(tool_call.attachments)
    UNION SELECT value ->> 'diff_hash' FROM tool_call, json_each(tool_call.diffs)
    UNION SELECT content_hash FROM artefact_version
    UNION SELECT content_hash FROM server_image
    UNION SELECT value ->> 'hash' FROM queued_prompt, json_each(queued_prompt.attachments)";

/// The tables whose rows name content files.
const NAMING_TABLES: [Table; 4] = [
    Table::Message,
    Table::ToolCall,
    Table::ArtefactVersion,
    Table::QueuedPrompt,
];

/// The hashes of the content files that a row names. A new column of hashes goes here and in `NAMED_HASHES`, and a new
/// table goes in `NAMING_TABLES`. The images of servers are no rows of the record, so `is_named_since` looks at them.
pub(crate) fn named_hashes(row: &Row) -> Vec<&str> {
    let mut hashes: Vec<&String> = Vec::new();
    match row {
        Row::Message(message) => {
            hashes.extend(&message.content_hash);
            hashes.extend(message.attachments.iter().map(|one| &one.hash));
        }
        Row::ToolCall(tool_call) => {
            hashes.extend(&tool_call.input_hash);
            hashes.extend(&tool_call.output_hash);
            hashes.extend(&tool_call.attachments);
            hashes.extend(tool_call.diffs.iter().map(|diff| &diff.diff_hash));
        }
        Row::ArtefactVersion(version) => hashes.push(&version.content_hash),
        Row::QueuedPrompt(prompt) => {
            hashes.extend(prompt.attachments.iter().map(|one| &one.hash));
        }
        Row::Chat(_)
        | Row::Project(_)
        | Row::Segment(_)
        | Row::Turn(_)
        | Row::Subagent(_)
        | Row::Approval(_)
        | Row::Question(_)
        | Row::Summary(_)
        | Row::OutsideSession(_)
        | Row::Usage(_)
        | Row::Layout(_)
        | Row::Artefact(_) => {}
    }
    hashes.into_iter().map(String::as_str).collect()
}

/// The start of a text, as long as a preview may be.
pub(crate) fn preview(text: &str) -> &str {
    &text[..text.floor_char_boundary(LARGEST_FIELD)]
}

/// The files that no row named at one moment, which a sweep may delete.
struct Unused {
    files: Vec<PathBuf>,
    /// The number of the last write before that moment.
    change: i64,
}

/// The content files of one data folder. Threads share it, because its lock keeps a sweep and a save apart.
#[derive(Debug)]
pub struct ContentStore {
    content: PathBuf,
    spool: PathBuf,
    lock: Mutex<()>,
}

impl ContentStore {
    pub fn new(folder: &DataFolder) -> ContentStore {
        ContentStore {
            content: folder.content(),
            spool: folder.spool(),
            lock: Mutex::new(()),
        }
    }

    /// Saves the bytes as a content file and gives its hash. `at` is the time in UTC milliseconds.
    /// The caller has an hour to save a row that names it.
    pub fn save(&self, database: &Database, bytes: &[u8], at: i64) -> Result<String, StoreError> {
        let hash = hash_of(bytes);
        let _guard = self.lock();
        let file = self.path(&hash);
        if !refresh(&file)? {
            let partial = self.spool.join(format!("{hash}.partial"));
            write_whole(&partial, bytes)?;
            self.put_in_place(&partial, &file)?;
        }
        add_row(database, &hash, bytes.len() as u64, at)?;
        Ok(hash)
    }

    /// Saves a file that a client uploaded. The caller has a day to save a row that names it.
    pub fn save_upload(
        &self,
        database: &Database,
        bytes: &[u8],
        at: i64,
    ) -> Result<String, StoreError> {
        let hash = self.save(database, bytes, at)?;
        database.connection.execute(
            "UPDATE content SET uploaded_at = ?2 WHERE hash = ?1",
            (&hash, at),
        )?;
        Ok(hash)
    }

    /// Turns a finished spool file into a content file and gives its hash.
    pub(crate) fn adopt(
        &self,
        database: &Database,
        spool_file: &Path,
        at: i64,
    ) -> Result<String, StoreError> {
        let (hash, size) = hash_file(spool_file).map_err(StoreError::io("read", spool_file))?;
        let _guard = self.lock();
        let file = self.path(&hash);
        if refresh(&file)? {
            fs::remove_file(spool_file).map_err(StoreError::io("delete", spool_file))?;
        } else {
            File::open(spool_file)
                .and_then(|handle| handle.sync_all())
                .map_err(StoreError::io("save", spool_file))?;
            // The last piece may be over an hour old, and the sweep goes by the file's time.
            refresh(spool_file)?;
            self.put_in_place(spool_file, &file)?;
        }
        add_row(database, &hash, size, at)?;
        Ok(hash)
    }

    /// Reads a content file. Fails with `ContentMissing` when there is none with this hash.
    pub fn read(&self, hash: &str) -> Result<Vec<u8>, StoreError> {
        let is_hash = hash.len() == 64 && hash.bytes().all(|byte| byte.is_ascii_hexdigit());
        if !is_hash {
            return Err(StoreError::ContentMissing(hash.to_string()));
        }
        let file = self.path(hash);
        fs::read(&file).map_err(|error| match error.kind() {
            io::ErrorKind::NotFound => StoreError::ContentMissing(hash.to_string()),
            _ => StoreError::io("read", &file)(error),
        })
    }

    /// Deletes each content file that no row names and that was last saved over an hour before `now`,
    /// or uploaded over a day before it. Gives the number deleted.
    ///
    /// Chats go on meanwhile. The locks are held for one file at a time.
    pub fn sweep(
        &self,
        database: &mut Database,
        now: SystemTime,
        stop: &StopSign,
    ) -> Result<usize, StoreError> {
        let unused = self.find_unused(database, now)?;
        let mut deleted = 0;
        for file in &unused.files {
            stop.pause()?;
            if self.delete_unused(database, file, unused.change, now)? {
                deleted += 1;
            }
        }

        for file in files_under(&self.spool)? {
            let _guard = self.lock();
            if file_name(&file).ends_with(".partial") && !is_young(&file, now)? {
                fs::remove_file(&file).map_err(StoreError::io("delete", &file))?;
            }
        }
        Ok(deleted)
    }

    fn find_unused(&self, database: &Database, now: SystemTime) -> Result<Unused, StoreError> {
        let since_1970 = now
            .duration_since(SystemTime::UNIX_EPOCH)
            .unwrap_or_default();
        let now_milliseconds = i64::try_from(since_1970.as_millis()).unwrap_or(i64::MAX);
        let snapshot =
            Transaction::new_unchecked(&database.connection, TransactionBehavior::Deferred)?;
        let change = change_number(&snapshot)?;
        let mut in_use = hashes(&snapshot, NAMED_HASHES, [])?;
        in_use.extend(hashes(
            &snapshot,
            "SELECT hash FROM content WHERE uploaded_at >= ?1",
            [now_milliseconds - YOUNG_UPLOAD_MILLISECONDS],
        )?);
        drop(snapshot);

        let mut files = Vec::new();
        for file in files_under(&self.content)? {
            if !in_use.contains(file_name(&file)) && !is_young(&file, now)? {
                files.push(file);
            }
        }
        Ok(Unused { files, change })
    }

    /// Deletes a file that no row named at the write `change`. Gives false when it has been saved or named since.
    fn delete_unused(
        &self,
        database: &mut Database,
        file: &Path,
        change: i64,
        now: SystemTime,
    ) -> Result<bool, StoreError> {
        let _guard = self.lock();
        let transaction = database.connection.transaction()?;
        let hash = file_name(file);
        if is_young(file, now)? || is_named_since(&transaction, hash, change)? {
            return Ok(false);
        }
        // The row goes first. A crash after it leaves a file that the next sweep finds.
        transaction.execute("DELETE FROM content WHERE hash = ?1", [hash])?;
        transaction.commit()?;
        fs::remove_file(file).map_err(StoreError::io("delete", file))?;
        Ok(true)
    }

    /// Where the text of a long message goes while it is still being written.
    pub(crate) fn spool_file(&self, message_id: &str) -> PathBuf {
        self.spool.join(format!("{message_id}.text"))
    }

    pub(crate) fn tool_spool(&self, id: &str) -> PathBuf {
        self.spool.join(format!("{id}.tool"))
    }

    pub(crate) fn append_tool_output(&self, id: &str, text: &str) -> Result<(), StoreError> {
        let path = self.tool_spool(id);
        OpenOptions::new()
            .append(true)
            .create(true)
            .mode(0o600)
            .open(&path)
            .and_then(|mut file| file.write_all(text.as_bytes()))
            .map_err(StoreError::io("append to", &path))
    }

    pub fn read_live_tool_output(&self, id: &str) -> Result<Option<Vec<u8>>, StoreError> {
        let path = self.tool_spool(id);
        match fs::read(&path) {
            Ok(bytes) => Ok(Some(bytes)),
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
            Err(error) => Err(StoreError::io("read", &path)(error)),
        }
    }

    /// Deletes every spool file. Only for the start of the helper, when nothing is being written.
    pub(crate) fn clear_spool(&self) -> Result<(), StoreError> {
        for file in files_under(&self.spool)? {
            fs::remove_file(&file).map_err(StoreError::io("delete", &file))?;
        }
        Ok(())
    }

    fn lock(&self) -> MutexGuard<'_, ()> {
        // The lock guards files, not data in memory, so a panic elsewhere leaves nothing half changed.
        self.lock.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub(crate) fn path(&self, hash: &str) -> PathBuf {
        path_of_hash(&self.content, hash)
    }

    fn put_in_place(&self, from: &Path, file: &Path) -> Result<(), StoreError> {
        let folder = file.parent().unwrap_or(&self.content);
        create_private_folder(folder)?;
        fs::rename(from, file).map_err(StoreError::io("rename", from))?;
        // A rename or a new folder is lost in a power cut until the folder that holds it is saved too.
        let mut folder = folder;
        loop {
            File::open(folder)
                .and_then(|handle| handle.sync_all())
                .map_err(StoreError::io("save", folder))?;
            match folder.parent() {
                Some(parent) if folder != self.content => folder = parent,
                _ => return Ok(()),
            }
        }
    }
}

/// The hash that names a file with these bytes.
pub(crate) fn hash_of(bytes: &[u8]) -> String {
    hexadecimal(&Sha256::digest(bytes))
}

/// Where the file with this hash goes in a folder of content.
pub(crate) fn path_of_hash(folder: &Path, hash: &str) -> PathBuf {
    folder.join(&hash[..2]).join(&hash[2..4]).join(hash)
}

/// The hashes that a query gives.
pub(crate) fn hashes(
    connection: &Connection,
    sql: &str,
    parameters: impl Params,
) -> Result<HashSet<String>, StoreError> {
    let hashes = connection
        .prepare(sql)?
        .query_map(parameters, |row| row.get(0))?
        .collect::<Result<HashSet<String>, rusqlite::Error>>()?;
    Ok(hashes)
}

/// Whether a write after `change` has left a row that names the hash.
fn is_named_since(connection: &Connection, hash: &str, change: i64) -> Result<bool, StoreError> {
    let is_server_image: bool = connection.query_row(
        "SELECT EXISTS (SELECT 1 FROM server_image WHERE content_hash = ?1)",
        [hash],
        |row| row.get(0),
    )?;
    if is_server_image {
        return Ok(true);
    }
    for table in NAMING_TABLES {
        let rows = read_rows(connection, table, "WHERE change > ?1", [change])?;
        if rows.iter().any(|row| named_hashes(row).contains(&hash)) {
            return Ok(true);
        }
    }
    Ok(false)
}

pub(crate) fn add_row(
    database: &Database,
    hash: &str,
    size: u64,
    at: i64,
) -> Result<(), StoreError> {
    database.connection.execute(
        "INSERT INTO content (hash, size, first_seen) VALUES (?1, ?2, ?3) ON CONFLICT (hash) DO NOTHING",
        (hash, i64::try_from(size).unwrap_or(i64::MAX), at),
    )?;
    Ok(())
}

/// Sets the file's time to now, so that the sweep leaves it alone. Gives false when there is no such file.
fn refresh(file: &Path) -> Result<bool, StoreError> {
    let result = OpenOptions::new()
        .append(true)
        .open(file)
        .and_then(|handle| handle.set_modified(SystemTime::now()));
    match result {
        Ok(()) => Ok(true),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(false),
        Err(error) => Err(StoreError::io("set the time of", file)(error)),
    }
}

fn is_young(file: &Path, now: SystemTime) -> Result<bool, StoreError> {
    let modified = match fs::metadata(file).and_then(|metadata| metadata.modified()) {
        Ok(modified) => modified,
        // It has just been moved to where it belongs.
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(true),
        Err(error) => return Err(StoreError::io("read the time of", file)(error)),
    };
    // A time after `now` gives an error, and such a file is young.
    let age = now.duration_since(modified).unwrap_or_default();
    Ok(age <= YOUNG)
}

fn write_whole(file: &Path, bytes: &[u8]) -> Result<(), StoreError> {
    OpenOptions::new()
        .create(true)
        .truncate(true)
        .write(true)
        .mode(0o600)
        .open(file)
        .and_then(|mut handle| {
            handle.write_all(bytes)?;
            handle.sync_all()
        })
        .map_err(StoreError::io("write", file))
}

fn hash_file(file: &Path) -> io::Result<(String, u64)> {
    let mut handle = File::open(file)?;
    let mut hasher = Sha256::new();
    let mut buffer = vec![0; 64 * 1024];
    let mut size = 0;
    loop {
        let count = handle.read(&mut buffer)?;
        if count == 0 {
            return Ok((hexadecimal(&hasher.finalize()), size));
        }
        hasher.update(&buffer[..count]);
        size += count as u64;
    }
}

fn hexadecimal(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

fn files_under(folder: &Path) -> Result<Vec<PathBuf>, StoreError> {
    let mut files = Vec::new();
    for entry in fs::read_dir(folder).map_err(StoreError::io("list", folder))? {
        let path = entry.map_err(StoreError::io("list", folder))?.path();
        if path.is_dir() {
            files.extend(files_under(&path)?);
        } else {
            files.push(path);
        }
    }
    Ok(files)
}

fn file_name(file: &Path) -> &str {
    file.file_name()
        .and_then(|name| name.to_str())
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use jdesk_core::record::{Patch, Table};
    use proptest::prelude::*;
    use serde_json::json;

    use super::*;
    use crate::testing::{chat, folder, patch, segment, tool_call, turn};

    const HOURS: Duration = Duration::from_secs(2 * 60 * 60);

    /// A store whose chat has two tool calls, `a` and `b`.
    fn store(parent: &tempfile::TempDir) -> (Database, ContentStore) {
        let folder = folder(parent);
        let mut database = Database::open(&folder).unwrap();
        database
            .write(&[
                chat("one", 1),
                segment("s", "one", 1),
                turn("t", "s", 1),
                tool_call("a", "one", "t", 1),
                tool_call("b", "one", "t", 2),
                patch(
                    Table::Artefact,
                    "file",
                    json!({ "chat_id": "one", "path": "a", "kind": "text", "created_at": 1 }),
                ),
            ])
            .unwrap();
        (database, ContentStore::new(&folder))
    }

    fn name_output(tool_call: &str, hash: Option<&str>) -> Patch {
        patch(Table::ToolCall, tool_call, json!({ "output_hash": hash }))
    }

    fn content_rows(database: &Database) -> i64 {
        database
            .connection
            .query_row("SELECT COUNT(*) FROM content", [], |row| row.get(0))
            .unwrap()
    }

    #[test]
    fn two_rows_share_one_file_until_neither_names_it() {
        let parent = tempfile::tempdir().unwrap();
        let (mut database, contents) = store(&parent);
        let first = contents.save(&database, b"the same output", 1).unwrap();
        let second = contents.save(&database, b"the same output", 2).unwrap();
        assert_eq!(first, second);
        assert_eq!(files_under(&contents.content).unwrap().len(), 1);
        assert_eq!(content_rows(&database), 1);
        database
            .write(&[
                name_output("a", Some(&first)),
                name_output("b", Some(&first)),
            ])
            .unwrap();
        let later = SystemTime::now() + HOURS;

        database.write(&[name_output("a", None)]).unwrap();
        assert_eq!(
            contents
                .sweep(&mut database, later, &StopSign::default())
                .unwrap(),
            0
        );
        assert_eq!(contents.read(&first).unwrap(), b"the same output");

        database.write(&[name_output("b", None)]).unwrap();
        assert_eq!(
            contents
                .sweep(&mut database, later, &StopSign::default())
                .unwrap(),
            1
        );
        assert!(matches!(
            contents.read(&first),
            Err(StoreError::ContentMissing(_))
        ));
        assert_eq!(content_rows(&database), 0);
    }

    #[test]
    fn a_file_whose_row_was_never_saved_goes_after_an_hour() {
        let parent = tempfile::tempdir().unwrap();
        let (mut database, contents) = store(&parent);
        // As a crash leaves it: one file with its content row, one without, and one half written.
        contents.save(&database, b"with a row", 1).unwrap();
        contents.save(&database, b"without a row", 1).unwrap();
        database
            .connection
            .execute("DELETE FROM content WHERE size = 13", [])
            .unwrap();
        fs::write(contents.spool.join("abc.partial"), "hal").unwrap();

        assert_eq!(
            contents
                .sweep(&mut database, SystemTime::now(), &StopSign::default())
                .unwrap(),
            0
        );
        assert_eq!(files_under(&contents.content).unwrap().len(), 2);
        let later = SystemTime::now() + HOURS;
        assert_eq!(
            contents
                .sweep(&mut database, later, &StopSign::default())
                .unwrap(),
            2
        );
        assert!(files_under(&contents.content).unwrap().is_empty());
        assert!(files_under(&contents.spool).unwrap().is_empty());
        assert_eq!(content_rows(&database), 0);
    }

    #[test]
    fn a_file_that_is_used_again_counts_as_young() {
        let parent = tempfile::tempdir().unwrap();
        let (mut database, contents) = store(&parent);
        let hash = contents.save(&database, b"old", 1).unwrap();
        let file = File::options()
            .append(true)
            .open(contents.path(&hash))
            .unwrap();
        file.set_modified(SystemTime::now() - HOURS).unwrap();

        contents.save(&database, b"old", 2).unwrap();
        assert_eq!(
            contents
                .sweep(&mut database, SystemTime::now(), &StopSign::default())
                .unwrap(),
            0
        );
    }

    #[test]
    fn a_file_that_is_named_or_saved_during_a_sweep_stays() {
        let parent = tempfile::tempdir().unwrap();
        let (mut database, contents) = store(&parent);
        let hashes = ["unused", "named", "saved", "image"].map(|text| {
            let hash = contents.save(&database, text.as_bytes(), 1).unwrap();
            let file = File::options().append(true).open(contents.path(&hash));
            let long_ago = SystemTime::now() - HOURS;
            file.unwrap().set_modified(long_ago).unwrap();
            hash
        });
        let now = SystemTime::now();
        let unused = contents.find_unused(&database, now).unwrap();
        assert_eq!(unused.files.len(), 4);

        database.write(&[name_place(8, &hashes[1])]).unwrap();
        contents.save(&database, b"saved", 2).unwrap();
        database
            .set_server_image("tides", Some(&hashes[3]))
            .unwrap();
        let mut deleted = |hash: &str| {
            let file = contents.path(hash);
            let deleted = contents.delete_unused(&mut database, &file, unused.change, now);
            deleted.unwrap()
        };
        assert_eq!(
            hashes.map(|hash| deleted(&hash)),
            [true, false, false, false]
        );
    }

    #[test]
    fn a_row_can_not_name_a_file_that_is_not_there() {
        let parent = tempfile::tempdir().unwrap();
        let (mut database, contents) = store(&parent);
        let hash = contents.save(&database, b"swept", 1).unwrap();
        contents
            .sweep(
                &mut database,
                SystemTime::now() + HOURS,
                &StopSign::default(),
            )
            .unwrap();
        let result = database.write(&[name_output("a", Some(&hash))]);
        assert!(matches!(result, Err(StoreError::ContentMissing(_))));
    }

    #[test]
    fn only_the_owner_can_read_a_file() {
        use std::os::unix::fs::PermissionsExt;
        let parent = tempfile::tempdir().unwrap();
        let (database, contents) = store(&parent);
        let hash = contents.save(&database, b"private", 1).unwrap();
        let mode = fs::metadata(contents.path(&hash))
            .unwrap()
            .permissions()
            .mode();
        assert_eq!(mode & 0o777, 0o600);
    }

    #[test]
    fn a_hash_from_outside_can_not_lead_out_of_the_folder() {
        let parent = tempfile::tempdir().unwrap();
        let (_database, contents) = store(&parent);
        for hash in ["", "../../jdesk.sqlite", "é"] {
            assert!(matches!(
                contents.read(hash),
                Err(StoreError::ContentMissing(_))
            ));
        }
    }

    fn diff(hash: &str) -> serde_json::Value {
        json!({ "path": "/work/list.txt", "added": 1, "removed": 0, "diff_hash": hash })
    }

    fn attachment(hash: &str) -> serde_json::Value {
        json!({ "hash": hash, "name": "list.txt", "mime_type": "text/plain", "size": 1 })
    }

    #[test]
    fn an_upload_that_no_row_names_stays_for_a_day() {
        let parent = tempfile::tempdir().unwrap();
        let (mut database, contents) = store(&parent);
        let now = SystemTime::now();
        let at = now
            .duration_since(SystemTime::UNIX_EPOCH)
            .unwrap()
            .as_millis() as i64;
        // Kept already, as an agent's output that has gone since.
        contents.save(&database, b"notes", at).unwrap();
        contents.save_upload(&database, b"notes", at).unwrap();
        let hour = Duration::from_secs(60 * 60);
        assert_eq!(
            contents
                .sweep(&mut database, now + 23 * hour, &StopSign::default())
                .unwrap(),
            0
        );
        assert_eq!(
            contents
                .sweep(&mut database, now + 25 * hour, &StopSign::default())
                .unwrap(),
            1
        );
    }

    /// The places that can name a file. Each index is one place.
    fn name_place(place: usize, hash: &str) -> Patch {
        match place {
            0 => patch(Table::ToolCall, "a", json!({ "input_hash": hash })),
            1 => patch(Table::ToolCall, "b", json!({ "output_hash": hash })),
            2 => patch(Table::ToolCall, "a", json!({ "attachments": [hash] })),
            3 => patch(
                Table::ToolCall,
                "b",
                json!({ "diffs": [diff(hash), diff(hash)] }),
            ),
            4 => patch(Table::ToolCall, "a", json!({ "diffs": [diff(hash)] })),
            5 => patch(
                Table::Message,
                "m",
                json!({ "chat_id": "one", "turn_id": "t", "position": 3, "role": "agent", "content_hash": hash }),
            ),
            6 => patch(
                Table::Message,
                "m",
                json!({ "chat_id": "one", "turn_id": "t", "position": 3, "role": "agent", "attachments": [attachment(hash)] }),
            ),
            7 => patch(
                Table::ArtefactVersion,
                "v",
                json!({ "artefact_id": "file", "position": 1, "content_hash": hash, "size": 1, "seen_at": 1 }),
            ),
            _ => patch(
                Table::QueuedPrompt,
                "q",
                json!({ "chat_id": "one", "position": 1, "text": "", "created_at": 1, "attachments": [attachment(hash)] }),
            ),
        }
    }

    #[derive(Debug, Clone)]
    enum Action {
        /// Saves one of a few contents and names it in one of the places.
        SaveAndName(u8, usize),
        /// Saves a content that no row will name.
        SaveOnly(u8),
        SweepNow,
        SweepLater,
    }

    fn actions() -> impl Strategy<Value = Vec<Action>> {
        let action = prop_oneof![
            4 => (0u8..4, 0usize..9).prop_map(|(content, place)| Action::SaveAndName(content, place)),
            1 => (0u8..4).prop_map(Action::SaveOnly),
            1 => Just(Action::SweepNow),
            2 => Just(Action::SweepLater),
        ];
        proptest::collection::vec(action, 1..24)
    }

    proptest! {
        #![proptest_config(ProptestConfig::with_cases(24))]

        #[test]
        fn no_row_ever_names_a_missing_file(actions in actions()) {
            let parent = tempfile::tempdir().unwrap();
            let (mut database, contents) = store(&parent);
            let mut named_now = [None; 9];
            for action in actions {
                match action {
                    Action::SaveAndName(content, place) => {
                        let hash = contents.save(&database, &[content], 1).unwrap();
                        database.write(&[name_place(place, &hash)]).unwrap();
                        named_now[place] = Some(content);
                    }
                    Action::SaveOnly(content) => {
                        contents.save(&database, &[content], 1).unwrap();
                    }
                    Action::SweepNow => {
                        prop_assert_eq!(contents.sweep(&mut database, SystemTime::now(), &StopSign::default()).unwrap(), 0);
                    }
                    Action::SweepLater => {
                        contents.sweep(&mut database, SystemTime::now() + HOURS, &StopSign::default()).unwrap();
                        let left = files_under(&contents.content).unwrap().len();
                        let named: HashSet<u8> = named_now.iter().flatten().copied().collect();
                        prop_assert_eq!(left, named.len());
                    }
                }
                for content in named_now.iter().flatten() {
                    let hash = hexadecimal(&Sha256::digest([*content]));
                    prop_assert_eq!(contents.read(&hash).unwrap(), vec![*content]);
                }
            }
        }
    }
}
