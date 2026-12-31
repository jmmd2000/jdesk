//! The content files in the backup folder.
//!
//! A file is copied when it is new, and deleted once no kept copy of the database can name it.

use std::fs::{self, File};
use std::io;
use std::path::{Path, PathBuf};

use rusqlite::Connection;
use time::Date;

use crate::content::{NAMED_HASHES, hashes, path_of_hash};
use crate::{ContentStore, Database, StopSign, StoreError};

/// The folder for content inside the backup folder.
const FOLDER: &str = "content";
/// How many files the table takes note of in one write. A backup that stops goes on from there.
const FILES_AT_ONCE: usize = 100;

/// Copies each file that the database copy at `copy` names and that the backup folder does not have.
/// Gives the hashes whose file is missing here too.
pub(crate) fn copy_new_files(
    database: &mut Database,
    contents: &ContentStore,
    copy: &Path,
    target: &Path,
    today: Date,
    stop: &StopSign,
) -> Result<Vec<String>, StoreError> {
    let named = hashes(&Connection::open(copy)?, NAMED_HASHES, [])?;
    let folder = target.display().to_string();
    let there = hashes(
        &database.connection,
        "SELECT hash FROM backup_file WHERE folder = ?1",
        [&folder],
    )?;

    let mut missing = Vec::new();
    let mut new: Vec<&String> = named.difference(&there).collect();
    new.sort();
    for some in new.chunks(FILES_AT_ONCE) {
        let mut copied = Vec::new();
        for hash in some {
            if copy_file(
                &contents.path(hash),
                &path_of_hash(&target.join(FOLDER), hash),
                stop,
            )? {
                copied.push(hash.as_str());
            } else {
                missing.push(hash.to_string());
            }
        }
        note_named(database, &folder, &copied, today)?;
    }
    let old: Vec<&str> = named.intersection(&there).map(String::as_str).collect();
    for some in old.chunks(FILES_AT_ONCE) {
        stop.pause()?;
        note_named(database, &folder, some, today)?;
    }
    Ok(missing)
}

/// Deletes the files that only copies from before `oldest_copy` named.
pub(crate) fn delete_old_files(
    database: &Database,
    target: &Path,
    oldest_copy: Date,
    stop: &StopSign,
) -> Result<(), StoreError> {
    let folder = target.display().to_string();
    let oldest_copy = oldest_copy.to_string();
    let old = hashes(
        &database.connection,
        "SELECT hash FROM backup_file WHERE folder = ?1 AND last_named_on < ?2",
        [&folder, &oldest_copy],
    )?;
    for hash in old {
        stop.pause()?;
        // The row goes first. A crash after it leaves a file too many, and never a row for a file that is gone.
        database.connection.execute(
            "DELETE FROM backup_file WHERE folder = ?1 AND hash = ?2",
            [&folder, &hash],
        )?;
        let file = path_of_hash(&target.join(FOLDER), &hash);
        match fs::remove_file(&file) {
            Err(error) if error.kind() != io::ErrorKind::NotFound => {
                return Err(StoreError::io("delete", &file)(error));
            }
            _ => {}
        }
    }
    Ok(())
}

/// Forgets what was copied to a folder. For one that has no copy of the database: it is new, or was emptied.
pub(crate) fn forget_files(database: &Database, target: &Path) -> Result<(), StoreError> {
    database.connection.execute(
        "DELETE FROM backup_file WHERE folder = ?1",
        [target.display().to_string()],
    )?;
    Ok(())
}

/// Whether a path in a backup folder is the folder that the content goes to.
pub fn is_backup_content(path: &Path) -> bool {
    let is_prefix = |entry: io::Result<fs::DirEntry>| {
        let name = entry.map(|entry| entry.file_name()).unwrap_or_default();
        name.len() == 2
            && name
                .to_string_lossy()
                .bytes()
                .all(|byte| byte.is_ascii_hexdigit())
    };
    path.file_name().is_some_and(|name| name == FOLDER)
        && fs::read_dir(path).is_ok_and(|mut entries| entries.all(is_prefix))
}

fn note_named(
    database: &mut Database,
    folder: &str,
    hashes: &[&str],
    today: Date,
) -> Result<(), StoreError> {
    let today = today.to_string();
    let transaction = database.connection.transaction()?;
    for hash in hashes {
        transaction
            .prepare_cached(
                "INSERT INTO backup_file (folder, hash, last_named_on) VALUES (?1, ?2, ?3)
                 ON CONFLICT (folder, hash) DO UPDATE SET last_named_on = excluded.last_named_on",
            )?
            .execute([folder, hash, &today])?;
    }
    transaction.commit()?;
    Ok(())
}

/// Copies one file, so that it is there under its own name only once it is whole and saved to disk.
/// Gives false when there is nothing to copy.
fn copy_file(from: &Path, to: &Path, stop: &StopSign) -> Result<bool, StoreError> {
    let partial: PathBuf = to.with_extension("partial");
    if let Some(folder) = to.parent() {
        fs::create_dir_all(folder).map_err(StoreError::io("create", folder))?;
    }
    let mut file = match File::open(from) {
        Ok(file) => file,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(false),
        Err(error) => return Err(StoreError::io("open", from)(error)),
    };
    stop.copy_file(&mut file, &partial)?;
    fs::rename(&partial, to).map_err(StoreError::io("rename", &partial))?;
    Ok(true)
}
