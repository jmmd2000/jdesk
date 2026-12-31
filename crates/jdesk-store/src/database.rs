use std::time::Duration;

use rusqlite::{Connection, OptionalExtension};

use crate::{DataFolder, StoreError, backup};

/// Each entry takes the schema from one version to the next. Never change or remove one: add another.
const MIGRATIONS: &[&str] = &[include_str!("migrations/0001_meta.sql")];

/// A single value the helper keeps about itself, in the `meta` table.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MetaKey {
    /// When the running helper started. It is cleared on a clean stop, so finding it at start means a crash.
    RunningSince,
    /// When the last full check of the database passed.
    LastCheckAt,
    /// When the last daily backup was made.
    LastBackupAt,
    /// When a full check last failed. It is cleared when one passes.
    LastCheckFailedAt,
    /// When a daily backup last failed. It is cleared when one works.
    LastBackupFailedAt,
}

impl MetaKey {
    fn name(self) -> &'static str {
        match self {
            MetaKey::RunningSince => "running_since",
            MetaKey::LastCheckAt => "last_check_at",
            MetaKey::LastBackupAt => "last_backup_at",
            MetaKey::LastCheckFailedAt => "last_check_failed_at",
            MetaKey::LastBackupFailedAt => "last_backup_failed_at",
        }
    }
}

/// How much room one table or index takes in the database file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TableSize {
    pub name: String,
    pub bytes: u64,
}

/// The open database.
pub struct Database {
    pub(crate) connection: Connection,
}

impl Database {
    /// Opens the database in `folder`, creating it when it is missing, and brings its schema up to date.
    /// Copies the database first when a migration is about to change an existing one.
    pub fn open(folder: &DataFolder) -> Result<Database, StoreError> {
        Database::open_with(folder, MIGRATIONS)
    }

    fn open_with(folder: &DataFolder, migrations: &[&str]) -> Result<Database, StoreError> {
        let connection = Connection::open(folder.database_file())?;
        connection.pragma_update(None, "journal_mode", "WAL")?;
        connection.pragma_update(None, "foreign_keys", true)?;
        connection.busy_timeout(Duration::from_secs(5))?;

        let mut database = Database { connection };
        database.migrate(folder, migrations)?;
        Ok(database)
    }

    fn migrate(&mut self, folder: &DataFolder, migrations: &[&str]) -> Result<(), StoreError> {
        let found = self.schema_version()?;
        let known = migrations.len();
        if found > known {
            return Err(StoreError::NewerDatabase { found, known });
        }
        if found == known {
            return Ok(());
        }
        if found > 0 {
            backup::copy_before_change(&self.connection, folder, "migration")?;
        }

        for (index, sql) in migrations.iter().enumerate().skip(found) {
            let transaction = self.connection.transaction()?;
            transaction.execute_batch(sql)?;
            transaction.pragma_update(None, "user_version", (index + 1) as u32)?;
            transaction.commit()?;
        }
        Ok(())
    }

    /// The number of migrations this database has had. SQLite keeps it in `user_version`.
    pub fn schema_version(&self) -> Result<usize, StoreError> {
        let version: u32 = self
            .connection
            .query_row("PRAGMA user_version", [], |row| row.get(0))?;
        Ok(version as usize)
    }

    /// Runs SQLite's full check. It reads the whole file, so it is slow on a large database.
    pub fn check(&self) -> Result<(), StoreError> {
        check_connection(&self.connection)
    }

    /// Reads a time the helper stored, in UTC milliseconds.
    pub fn meta_time(&self, key: MetaKey) -> Result<Option<i64>, StoreError> {
        let value: Option<String> = self
            .connection
            .query_row(
                "SELECT value FROM meta WHERE key = ?1",
                [key.name()],
                |row| row.get(0),
            )
            .optional()?;
        Ok(value.and_then(|text| text.parse().ok()))
    }

    /// Stores a time, in UTC milliseconds.
    pub fn set_meta_time(&self, key: MetaKey, time: i64) -> Result<(), StoreError> {
        self.connection.execute(
            "INSERT INTO meta (key, value) VALUES (?1, ?2) ON CONFLICT (key) DO UPDATE SET value = excluded.value",
            (key.name(), time.to_string()),
        )?;
        Ok(())
    }

    pub fn clear_meta(&self, key: MetaKey) -> Result<(), StoreError> {
        self.connection
            .execute("DELETE FROM meta WHERE key = ?1", [key.name()])?;
        Ok(())
    }

    /// The size of every table and index, largest first.
    pub fn table_sizes(&self) -> Result<Vec<TableSize>, StoreError> {
        let mut statement = self.connection.prepare(
            "SELECT name, SUM(pgsize) FROM dbstat GROUP BY name ORDER BY SUM(pgsize) DESC, name",
        )?;
        let rows = statement.query_map([], |row| {
            let bytes: i64 = row.get(1)?;
            Ok(TableSize {
                name: row.get(0)?,
                bytes: u64::try_from(bytes).unwrap_or_default(),
            })
        })?;
        Ok(rows.collect::<Result<Vec<TableSize>, rusqlite::Error>>()?)
    }
}

pub(crate) fn check_connection(connection: &Connection) -> Result<(), StoreError> {
    let mut statement = connection.prepare("PRAGMA integrity_check")?;
    let lines = statement
        .query_map([], |row| row.get::<_, String>(0))?
        .collect::<Result<Vec<String>, rusqlite::Error>>()?;
    if lines == ["ok"] {
        return Ok(());
    }
    Err(StoreError::CheckFailed(lines.join("; ")))
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::*;

    fn test_folder(parent: &tempfile::TempDir) -> DataFolder {
        DataFolder::open(&parent.path().join("jdesk_test")).unwrap()
    }

    #[test]
    fn a_new_database_is_at_the_newest_schema() {
        let parent = tempfile::tempdir().unwrap();
        let database = Database::open(&test_folder(&parent)).unwrap();
        assert_eq!(database.schema_version().unwrap(), MIGRATIONS.len());
        database.check().unwrap();
    }

    #[test]
    fn a_second_open_changes_nothing() {
        let parent = tempfile::tempdir().unwrap();
        let folder = test_folder(&parent);
        Database::open(&folder)
            .unwrap()
            .set_meta_time(MetaKey::LastCheckAt, 42)
            .unwrap();
        let database = Database::open(&folder).unwrap();
        assert_eq!(database.meta_time(MetaKey::LastCheckAt).unwrap(), Some(42));
        assert_eq!(
            fs::read_dir(folder.backups().join("before-change"))
                .map(|entries| entries.count())
                .unwrap_or(0),
            0
        );
    }

    #[test]
    fn a_migration_copies_the_database_first() {
        let parent = tempfile::tempdir().unwrap();
        let folder = test_folder(&parent);
        Database::open_with(&folder, &MIGRATIONS[..1])
            .unwrap()
            .set_meta_time(MetaKey::LastCheckAt, 7)
            .unwrap();

        let longer = [
            MIGRATIONS[0],
            "CREATE TABLE extra (id INTEGER PRIMARY KEY) STRICT;",
        ];
        let database = Database::open_with(&folder, &longer).unwrap();
        assert_eq!(database.schema_version().unwrap(), 2);

        let copies: Vec<_> = fs::read_dir(folder.backups().join("before-change"))
            .unwrap()
            .collect();
        assert_eq!(copies.len(), 1);
        let copy = Connection::open(copies[0].as_ref().unwrap().path()).unwrap();
        let version: u32 = copy
            .query_row("PRAGMA user_version", [], |row| row.get(0))
            .unwrap();
        assert_eq!(version, 1);
    }

    #[test]
    fn a_failed_migration_leaves_the_schema_where_it_was() {
        let parent = tempfile::tempdir().unwrap();
        let folder = test_folder(&parent);
        Database::open_with(&folder, &MIGRATIONS[..1]).unwrap();

        let broken = [
            MIGRATIONS[0],
            "CREATE TABLE extra (id INTEGER PRIMARY KEY) STRICT; THIS IS NOT SQL;",
        ];
        assert!(Database::open_with(&folder, &broken).is_err());

        let database = Database::open_with(&folder, &MIGRATIONS[..1]).unwrap();
        assert_eq!(database.schema_version().unwrap(), 1);
        let tables: i64 = database
            .connection
            .query_row(
                "SELECT COUNT(*) FROM sqlite_schema WHERE name = 'extra'",
                [],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(tables, 0);
    }

    #[test]
    fn refuses_a_database_newer_than_itself() {
        let parent = tempfile::tempdir().unwrap();
        let folder = test_folder(&parent);
        let longer = [
            MIGRATIONS[0],
            "CREATE TABLE extra (id INTEGER PRIMARY KEY) STRICT;",
        ];
        Database::open_with(&folder, &longer).unwrap();

        let result = Database::open_with(&folder, &MIGRATIONS[..1]);
        assert!(matches!(
            result,
            Err(StoreError::NewerDatabase { found: 2, known: 1 })
        ));
    }

    #[test]
    fn lists_table_sizes() {
        let parent = tempfile::tempdir().unwrap();
        let database = Database::open(&test_folder(&parent)).unwrap();
        let sizes = database.table_sizes().unwrap();
        assert!(
            sizes
                .iter()
                .any(|size| size.name == "meta" && size.bytes > 0)
        );
    }
}
