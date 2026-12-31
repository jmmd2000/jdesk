//! The folder that the user chose for the daily backup, and what is in it.

use std::path::{Path, PathBuf};

use rusqlite::{Connection, OptionalExtension};

use crate::backup::daily_copies;
use crate::{Database, MetaKey, Reader, StoreError};

impl Database {
    /// Sets the folder, or goes back to the one inside the data folder. The new one has no backup of today, so one is due.
    pub fn set_backup_folder(&mut self, folder: Option<&Path>) -> Result<(), StoreError> {
        let transaction = self.connection.transaction()?;
        if chosen(&transaction)?.as_deref() == folder {
            return Ok(());
        }
        transaction.execute("DELETE FROM backup_folder", [])?;
        if let Some(folder) = folder {
            transaction.execute(
                "INSERT INTO backup_folder (id, path) VALUES (1, ?1)",
                [folder.display().to_string()],
            )?;
        }
        for key in [MetaKey::LastBackupAt, MetaKey::LastBackupFailedAt] {
            transaction.execute("DELETE FROM meta WHERE key = ?1", [key.name()])?;
        }
        transaction.commit()?;
        Ok(())
    }
}

impl Reader {
    /// `None` when the user has chosen none.
    pub fn backup_folder(&self) -> Result<Option<PathBuf>, StoreError> {
        chosen(&self.connection)
    }

    /// The size of the backups in `folder`. The content is added up from the database, because a folder on a Windows
    /// drive takes long to list.
    pub fn backup_bytes(&self, folder: &Path) -> Result<u64, StoreError> {
        if !folder.is_dir() {
            return Ok(0);
        }
        let content: i64 = self.connection.query_row(
            "SELECT coalesce(sum(bytes), 0) FROM backup_file WHERE folder = ?1",
            [folder.display().to_string()],
            |row| row.get(0),
        )?;
        let mut total = u64::try_from(content).unwrap_or_default();
        for date in daily_copies(folder)? {
            let copy = folder.join(format!("{date}.sqlite"));
            total += copy.metadata().map_or(0, |metadata| metadata.len());
        }
        Ok(total)
    }
}

fn chosen(connection: &Connection) -> Result<Option<PathBuf>, StoreError> {
    let path: Option<String> = connection
        .query_row("SELECT path FROM backup_folder", [], |row| row.get(0))
        .optional()?;
    Ok(path.map(PathBuf::from))
}
