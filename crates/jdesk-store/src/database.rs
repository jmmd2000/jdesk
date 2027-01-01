use std::path::Path;
use std::time::Duration;

use rusqlite::{Connection, OptionalExtension, TransactionBehavior};

use crate::{DataFolder, StopSign, StoreError, backup};

/// How long a chat's write waits for the other connection. That one writes in small steps, so only a disk that stands still
/// keeps it long. A write that gives up costs the chat its turn.
const WRITE_WAIT: Duration = Duration::from_secs(60 * 60);
/// How long slow work waits for its turn to write. What fails is done at its next run.
const UPKEEP_WAIT: Duration = Duration::from_secs(30);

/// Each entry takes the schema from one version to the next. Never change or remove one: add another.
const MIGRATIONS: &[&str] = &[
    include_str!("migrations/0001_meta.sql"),
    include_str!("migrations/0002_record.sql"),
    include_str!("migrations/0003_content.sql"),
    include_str!("migrations/0004_removed_prompts.sql"),
    include_str!("migrations/0005_chat_state.sql"),
    include_str!("migrations/0006_backup_file.sql"),
    include_str!("migrations/0007_requests_and_queue.sql"),
    include_str!("migrations/0008_session_options.sql"),
    include_str!("migrations/0009_attachments.sql"),
    include_str!("migrations/0010_folder_trust.sql"),
    include_str!("migrations/0011_project.sql"),
    include_str!("migrations/0012_layout.sql"),
    include_str!("migrations/0013_quota.sql"),
    include_str!("migrations/0014_diffs.sql"),
    include_str!("migrations/0015_artefact.sql"),
    include_str!("migrations/0016_order.sql"),
    include_str!("migrations/0017_account.sql"),
    include_str!("migrations/0018_offer.sql"),
    include_str!("migrations/0019_deleted.sql"),
    include_str!("migrations/0020_standing_question.sql"),
    include_str!("migrations/0021_note.sql"),
    include_str!("migrations/0022_message_owner.sql"),
    include_str!("migrations/0023_outside.sql"),
    include_str!("migrations/0024_settings.sql"),
    include_str!("migrations/0025_summary.sql"),
    include_str!("migrations/0026_servers.sql"),
    include_str!("migrations/0027_summary_model.sql"),
    include_str!("migrations/0028_project_summary.sql"),
    include_str!("migrations/0029_backup_folder.sql"),
    include_str!("migrations/0030_messages_only.sql"),
    include_str!("migrations/0031_introduction.sql"),
    include_str!("migrations/0032_server_image.sql"),
    include_str!("migrations/0033_alerts.sql"),
    include_str!("migrations/0034_scripts_on.sql"),
    include_str!("migrations/0035_shared_server.sql"),
    include_str!("migrations/0036_message_into_turn.sql"),
    include_str!("migrations/0037_told_options.sql"),
    include_str!("migrations/0038_answers.sql"),
];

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
    pub(crate) fn name(self) -> &'static str {
        match self {
            MetaKey::RunningSince => "running_since",
            MetaKey::LastCheckAt => "last_check_at",
            MetaKey::LastBackupAt => "last_backup_at",
            MetaKey::LastCheckFailedAt => "last_check_failed_at",
            MetaKey::LastBackupFailedAt => "last_backup_failed_at",
        }
    }
}

/// The open database, on a connection that writes.
///
/// The writer has one and the upkeep has another. SQLite lets one of them write at a time, and the other waits.
pub struct Database {
    pub(crate) connection: Connection,
}

impl Database {
    /// Opens the database in `folder`, creating it when it is missing, and brings its schema up to date.
    /// Copies the database first when a migration is about to change an existing one.
    pub fn open(folder: &DataFolder) -> Result<Database, StoreError> {
        let mut database = Database::open_with(folder, MIGRATIONS)?;
        database.open_search(folder)?;
        Ok(database)
    }

    /// Opens another connection to a database that `open` has brought up to date. It is for slow work: once the sign
    /// is given, every query on it fails.
    pub fn open_for_upkeep(folder: &DataFolder, stop: &StopSign) -> Result<Database, StoreError> {
        let mut database = Database::open(folder)?;
        // Chats that write without a pause leave it few chances, and it has the time.
        database.connection.busy_timeout(UPKEEP_WAIT)?;
        stop.watch(&mut database.connection)?;
        Ok(database)
    }

    fn open_with(folder: &DataFolder, migrations: &[&str]) -> Result<Database, StoreError> {
        let mut connection = Connection::open(folder.database_file())?;
        connection.pragma_update(None, "journal_mode", "WAL")?;
        connection.pragma_update(None, "foreign_keys", true)?;
        connection.busy_timeout(WRITE_WAIT)?;
        // A transaction that reads first and then writes fails at once if the other connection wrote in between.
        connection.set_transaction_behavior(TransactionBehavior::Immediate);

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

        self.apply_migrations(migrations, found)
    }

    fn apply_migrations(&mut self, migrations: &[&str], done: usize) -> Result<(), StoreError> {
        for (index, sql) in migrations.iter().enumerate().skip(done) {
            let transaction = self.connection.transaction()?;
            transaction.execute_batch(sql)?;
            transaction.pragma_update(None, "user_version", (index + 1) as u32)?;
            transaction.commit()?;
        }
        Ok(())
    }

    /// Makes a new database that is not worth keeping. It is fast, and a crash can damage it.
    pub(crate) fn open_scratch(file: &Path) -> Result<Database, StoreError> {
        let connection = Connection::open(file)?;
        connection.pragma_update(None, "journal_mode", "MEMORY")?;
        connection.pragma_update(None, "synchronous", "OFF")?;
        connection.pragma_update(None, "foreign_keys", true)?;
        let mut database = Database { connection };
        database.apply_migrations(MIGRATIONS, 0)?;
        Ok(database)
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
        meta_time(&self.connection, key)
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
}

pub(crate) fn meta_time(connection: &Connection, key: MetaKey) -> Result<Option<i64>, StoreError> {
    let value: Option<String> = connection
        .query_row(
            "SELECT value FROM meta WHERE key = ?1",
            [key.name()],
            |row| row.get(0),
        )
        .optional()?;
    Ok(value.and_then(|text| text.parse().ok()))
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

    use jdesk_core::record::{Row, SegmentSource, Table};
    use serde_json::json;

    use super::*;
    use crate::Reader;
    use crate::tables::read_rows;
    use crate::testing::{chat, patch, summary};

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
    fn alerts_stay_on_in_a_database_that_was_used_and_are_off_in_a_new_one() {
        let alerts_after = |fill: &dyn Fn(&Database)| {
            let parent = tempfile::tempdir().unwrap();
            let folder = test_folder(&parent);
            fill(&Database::open_with(&folder, &MIGRATIONS[..32]).unwrap());
            Database::open(&folder).unwrap();
            let settings = crate::Reader::open(&folder).unwrap().settings().unwrap();
            let alerts = settings.alerts;
            [alerts.needs_answer, alerts.finished, alerts.failed]
        };
        let used = |database: &Database| {
            database.set_meta_time(MetaKey::RunningSince, 7).unwrap();
        };
        let saved = |text: &str| {
            let text = text.to_string();
            move |database: &Database| {
                used(database);
                let sql = "INSERT INTO settings (id, settings) VALUES (1, ?1)";
                database.connection.execute(sql, [&text]).unwrap();
            }
        };

        assert_eq!(alerts_after(&|_| {}), [false; 3]);
        assert_eq!(alerts_after(&used), [true; 3]);
        assert_eq!(alerts_after(&saved(r#"{"keep_awake":false}"#)), [true; 3]);
        let chosen = r#"{"alerts":{"needs_answer":true,"finished":false,"failed":false}}"#;
        assert_eq!(alerts_after(&saved(chosen)), [true, false, false]);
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
    fn chats_from_before_the_order_by_write_keep_their_order() {
        let parent = tempfile::tempdir().unwrap();
        let folder = test_folder(&parent);
        let old = Database::open_with(&folder, &MIGRATIONS[..15]).unwrap();
        for (id, time) in [("b", 5), ("c", 9), ("a", 5)] {
            let insert =
                "INSERT INTO chat (id, folder, origin, created_at, last_activity_at, change)
                 VALUES (?1, '/work', 'jdesk', 1, ?2, 1)";
            old.connection.execute(insert, (id, time)).unwrap();
        }
        drop(old);

        let mut database = Database::open(&folder).unwrap();
        database.write(&[chat("new", 1)]).unwrap();
        let page = Reader::open(&folder)
            .unwrap()
            .chats(None, 10, None)
            .unwrap();
        let ids: Vec<String> = page
            .rows
            .into_iter()
            .filter_map(|row| match row {
                Row::Chat(chat) => Some(chat.id),
                _ => None,
            })
            .collect();
        assert_eq!(ids, ["new", "c", "b", "a"]);
    }

    #[test]
    fn a_question_from_before_one_could_stand_is_kept_as_it_was() {
        let parent = tempfile::tempdir().unwrap();
        let folder = test_folder(&parent);
        let old = Database::open_with(&folder, &MIGRATIONS[..19]).unwrap();
        old.connection
            .execute_batch(
                r#"INSERT INTO chat (id, folder, origin, created_at, last_activity_at, change)
                     VALUES ('one', '/work', 'jdesk', 1, 1, 1);
                   INSERT INTO segment (id, chat_id, position, agent, source, started_at, change)
                     VALUES ('s', 'one', 1, 'claude', 'live', 1, 1);
                   INSERT INTO turn (id, segment_id, position, kind, status, started_at, change)
                     VALUES ('t', 's', 1, 'prompt', 'ended', 1, 1);
                   INSERT INTO question (id, turn_id, chat_id, position, request_id, message, options, asked_at, answered_at, answer, change)
                     VALUES ('q', 't', 'one', 3, '7', 'Which bed?', '{"a":1}', 4, 5, '"cancelled"', 6);"#,
            )
            .unwrap();
        drop(old);

        let mut database = Database::open(&folder).unwrap();
        let row = read_rows(&database.connection, Table::Question, "", []).unwrap();
        let [Row::Question(question)] = row.as_slice() else {
            panic!("not one question: {row:?}");
        };
        assert_eq!(question.request_id, Some(json!(7)));
        assert_eq!((question.position, question.change), (3, 6));
        assert_eq!(question.message, "Which bed?");
        assert_eq!(question.answer, Some(json!("cancelled")));
        let stands = json!({ "chat_id": "one", "turn_id": "t", "position": 4, "options": {}, "asked_at": 6 });
        database
            .write(&[patch(Table::Question, "standing", stands)])
            .unwrap();
        database.check().unwrap();
    }

    #[test]
    fn a_note_stays_when_it_becomes_a_summary() {
        let parent = tempfile::tempdir().unwrap();
        let folder = test_folder(&parent);
        let old = Database::open_with(&folder, &MIGRATIONS[..24]).unwrap();
        old.connection
            .execute_batch(
                r#"INSERT INTO chat (id, folder, origin, created_at, last_activity_at, change)
                     VALUES ('one', '/work', 'jdesk', 1, 1, 1);
                   INSERT INTO segment (id, chat_id, position, agent, source, started_at, change)
                     VALUES ('s', 'one', 1, 'claude', 'live', 1, 1);
                   INSERT INTO turn (id, segment_id, position, kind, status, started_at, change)
                     VALUES ('t', 's', 2, 'note', 'ended', 1, 1);
                   INSERT INTO turn (id, segment_id, position, kind, status, started_at, ended_at, change)
                     VALUES ('first', 's', 1, 'prompt', 'ended', 1, 1, 1),
                       ('later', 's', 3, 'prompt', 'ended', 2, 2, 1);
                   INSERT INTO note (id, chat_id, agent, raw, written_at, change)
                     VALUES ('t-note', 'one', 'claude', 'Twelve jars.', 1, 1);
                   INSERT INTO layout (id, layout, change) VALUES ('layout',
                     '{"docks":{"left":{"is_open":true,"panels":["note","chats"],"width":null}},"hidden":["note"]}', 1);"#,
            )
            .unwrap();
        drop(old);

        let database = Database::open(&folder).unwrap();
        database.check().unwrap();
        let mut reader = Reader::open(&folder).unwrap();
        let listed = reader.chats(None, 10, None).unwrap().rows;
        let summary = listed.into_iter().find_map(|row| match row {
            Row::Summary(summary) => Some(summary),
            _ => None,
        });
        let summary = summary.unwrap();
        assert_eq!(summary.raw, "Twelve jars.");
        assert_eq!(
            (summary.model, summary.last_turn_id.as_deref()),
            (None, Some("first"))
        );
        let text = |query: &str| -> String {
            database
                .connection
                .query_row(query, [], |row| row.get(0))
                .unwrap()
        };
        assert_eq!(text("SELECT kind FROM turn WHERE id = 't'"), "summary");
        assert_eq!(
            text("SELECT layout FROM layout"),
            r#"{"docks":{"left":{"is_open":true,"panels":["summary","chats"],"width":null}},"hidden":["summary"]}"#
        );
    }

    #[test]
    fn a_database_from_before_the_shared_servers_keeps_its_settings_and_its_alerts() {
        let parent = tempfile::tempdir().unwrap();
        let folder = test_folder(&parent);
        let old = Database::open_with(&folder, &MIGRATIONS[..33]).unwrap();
        old.set_meta_time(MetaKey::RunningSince, 7).unwrap();
        let saved = r#"{"alerts":{"needs_answer":false,"finished":false,"failed":true},"keep_awake":false,"live_limit":4}"#;
        let insert = "INSERT INTO settings (id, settings) VALUES (1, ?1)";
        old.connection.execute(insert, [saved]).unwrap();
        assert_eq!(old.schema_version().unwrap(), 33);
        drop(old);

        let database = Database::open(&folder).unwrap();
        assert_eq!(database.schema_version().unwrap(), MIGRATIONS.len());
        let kept: String = database
            .connection
            .query_row("SELECT settings FROM settings", [], |row| row.get(0))
            .unwrap();
        assert_eq!(kept, saved);
        let reader = Reader::open(&folder).unwrap();
        assert_eq!(reader.settings().unwrap().live_limit, Some(4));
        assert_eq!(reader.shared_servers().unwrap(), []);
        database.check().unwrap();
    }

    #[test]
    fn scripts_are_on_for_an_artefact_that_nobody_has_set() {
        let parent = tempfile::tempdir().unwrap();
        let folder = test_folder(&parent);
        let old = Database::open_with(&folder, &MIGRATIONS[..33]).unwrap();
        // `off` was turned on and off again after its version. `same` has a newer version, written together with its row.
        old.connection
            .execute_batch(
                "INSERT INTO chat (id, folder, origin, created_at, last_activity_at, change)
                   VALUES ('one', '/work', 'jdesk', 1, 1, 1);
                 INSERT INTO artefact (id, chat_id, path, kind, scripts_allowed, created_at, change)
                   VALUES ('same', 'one', 'a.html', 'html', 0, 1, 7), ('off', 'one', 'b.html', 'html', 0, 1, 9),
                     ('on', 'one', 'c.html', 'html', 1, 1, 9);
                 INSERT INTO artefact_version (id, artefact_id, position, content_hash, size, seen_at, change)
                   VALUES ('1', 'same', 1, 'h', 1, 1, 3), ('2', 'same', 2, 'h', 1, 1, 7), ('3', 'off', 1, 'h', 1, 1, 7),
                     ('4', 'on', 1, 'h', 1, 1, 7);",
            )
            .unwrap();
        drop(old);

        let mut database = Database::open(&folder).unwrap();
        let new = json!({ "chat_id": "one", "path": "d.html", "kind": "html", "created_at": 1 });
        database
            .write(&[patch(Table::Artefact, "new", new)])
            .unwrap();
        let rows = read_rows(&database.connection, Table::Artefact, "ORDER BY id", []).unwrap();
        let allowed: Vec<(&str, bool)> = rows
            .iter()
            .filter_map(|row| match row {
                Row::Artefact(artefact) => Some((artefact.id.as_str(), artefact.scripts_allowed)),
                _ => None,
            })
            .collect();
        assert_eq!(
            allowed,
            [("new", true), ("off", false), ("on", true), ("same", true)]
        );
    }

    #[test]
    fn a_chat_from_before_the_summaries_can_have_one() {
        let parent = tempfile::tempdir().unwrap();
        let folder = test_folder(&parent);
        let old = Database::open_with(&folder, &MIGRATIONS[..20]).unwrap();
        old.connection
            .execute_batch(
                "INSERT INTO chat (id, folder, origin, created_at, last_activity_at, change)
                   VALUES ('one', '/work', 'jdesk', 1, 1, 1);
                 INSERT INTO segment (id, chat_id, position, agent, source, started_at, change)
                   VALUES ('s', 'one', 1, 'claude', 'live', 1, 1);",
            )
            .unwrap();
        drop(old);

        let mut database = Database::open(&folder).unwrap();
        database.write(&[summary("n", "one")]).unwrap();
        let mut reader = Reader::open(&folder).unwrap();
        let resume = reader.resume_point("one").unwrap().unwrap();
        assert_eq!(resume.segment.handover_text, None);
        database.check().unwrap();
    }

    #[test]
    fn a_chat_from_before_the_outside_ones_keeps_its_place_among_them() {
        let parent = tempfile::tempdir().unwrap();
        let folder = test_folder(&parent);
        let old = Database::open_with(&folder, &MIGRATIONS[..22]).unwrap();
        old.connection
            .execute_batch(
                "INSERT INTO chat (id, folder, origin, created_at, last_activity_at, activity_change, change)
                   VALUES ('one', '/work', 'jdesk', 1, 5, 1, 1), ('two', '/work', 'jdesk', 1, 9, 2, 2);
                 INSERT INTO segment (id, chat_id, position, agent, source, started_at, change)
                   VALUES ('s', 'one', 1, 'claude', 'live', 1, 1);",
            )
            .unwrap();
        drop(old);

        let mut database = Database::open(&folder).unwrap();
        let read = json!({ "chat_id": "outside", "position": 1, "agent": "claude", "source": "read", "started_at": 1 });
        database
            .write(&[chat("outside", 1), patch(Table::Segment, "read", read)])
            .unwrap();
        database.write(&[chat("outside", 7)]).unwrap();
        let mut reader = Reader::open(&folder).unwrap();
        let order: Vec<(String, SegmentSource)> = reader
            .chats(None, 10, None)
            .unwrap()
            .rows
            .into_iter()
            .filter_map(|row| match row {
                Row::Chat(chat) => Some((chat.id, chat.source)),
                _ => None,
            })
            .collect();
        assert_eq!(
            order,
            [
                ("two".to_string(), SegmentSource::Live),
                ("outside".to_string(), SegmentSource::Read),
                ("one".to_string(), SegmentSource::Live),
            ]
        );
        assert_eq!(
            reader.resume_point("one").unwrap().unwrap().segment.fork_of,
            None
        );
        database.check().unwrap();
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
}
