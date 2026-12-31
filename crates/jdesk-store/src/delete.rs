//! Deletes a chat for good.

use std::fs;
use std::io::ErrorKind;

use jdesk_core::api::Gone;
use jdesk_core::record::Table;
use rusqlite::{Connection, OptionalExtension};

use crate::tables::read_rows;
use crate::write::{change_number, set_change_number};
use crate::{DataFolder, Database, Reader, StoreError, Written};

const OF_CHAT: &str = "chat_id = ?1";
const OF_SEGMENTS: &str = "segment_id IN (SELECT id FROM segment WHERE chat_id = ?1)";
const OF_TURNS: &str =
    "turn_id IN (SELECT turn.id FROM turn JOIN segment ON segment.id = turn.segment_id
                        WHERE segment.chat_id = ?1)";

/// The tables that hold rows of a chat, with what picks the rows. A row goes before the ones it points at.
const CHAT_TABLES: [(&str, &str); 13] = [
    (
        "artefact_version",
        "artefact_id IN (SELECT id FROM artefact WHERE chat_id = ?1)",
    ),
    ("artefact", OF_CHAT),
    ("usage", OF_TURNS),
    ("approval", OF_CHAT),
    ("question", OF_CHAT),
    ("message", OF_CHAT),
    ("tool_call", OF_CHAT),
    ("subagent", OF_CHAT),
    ("queued_prompt", OF_CHAT),
    ("summary", OF_CHAT),
    ("turn", OF_SEGMENTS),
    ("segment", OF_CHAT),
    ("chat", "id = ?1"),
];

/// A chat, then the chats it started, the ones those started, and so on.
const FAMILY: &str = "WITH RECURSIVE family (id, depth) AS (
    SELECT id, 0 FROM chat WHERE id = ?1
    UNION
    SELECT chat.id, family.depth + 1 FROM chat JOIN family ON chat.parent_chat_id = family.id
  ) SELECT id FROM family ORDER BY depth, id";

impl Reader {
    /// The chat and every chat that its turns started. Empty when there is no such chat.
    pub fn family(&mut self, chat_id: &str) -> Result<Vec<String>, StoreError> {
        family(&self.connection, chat_id)
    }
}

fn family(connection: &Connection, chat_id: &str) -> Result<Vec<String>, StoreError> {
    let ids = connection
        .prepare_cached(FAMILY)?
        .query_map([chat_id], |row| row.get(0))?
        .collect::<Result<Vec<String>, rusqlite::Error>>()?;
    Ok(ids)
}

impl Database {
    /// Deletes the rows of a chat and of every chat that its turns started, all or none. The chats must be asleep.
    /// Their content files go with the next sweep, unless another row names them. A session from outside that was one of
    /// them is hidden, because its agent goes on listing it.
    pub fn delete_chat(&mut self, chat_id: &str) -> Result<Written, StoreError> {
        let transaction = self.connection.transaction()?;
        let change = change_number(&transaction)? + 1;
        let mut gone = Vec::new();
        // The last one goes first, because a chat points at the turn that started it.
        for id in family(&transaction, chat_id)?.into_iter().rev() {
            let generation: Option<i64> = transaction
                .query_row("SELECT generation FROM chat WHERE id = ?1", [&id], |row| {
                    row.get(0)
                })
                .optional()?;
            let generation = generation.unwrap_or_default() + 1;
            transaction.execute(
                "INSERT OR IGNORE INTO deleted_session (agent, session_id)
                 SELECT agent, session_id FROM segment WHERE chat_id = ?1 AND session_id IS NOT NULL",
                [&id],
            )?;
            transaction.execute(
                "UPDATE outside_session SET chat_id = NULL, hidden = 1, change = ?2 WHERE chat_id = ?1",
                (&id, change),
            )?;
            // It has what was said in the chat. A new one can be made from the others.
            transaction.execute(
                "DELETE FROM project_summary WHERE EXISTS (
                   SELECT 1 FROM json_each(project_summary.chats) WHERE value ->> 'chat_id' = ?1)",
                [&id],
            )?;
            for (table, rows) in CHAT_TABLES {
                transaction.execute(&format!("DELETE FROM {table} WHERE {rows}"), [&id])?;
            }
            transaction.execute(
                "INSERT INTO deleted_chat (id, generation, change) VALUES (?1, ?2, ?3)",
                (&id, generation, change),
            )?;
            gone.push(Gone {
                chat_id: id,
                generation,
                change,
            });
        }
        set_change_number(&transaction, change)?;
        let rows = read_rows(
            &transaction,
            Table::OutsideSession,
            "WHERE change = ?1",
            [change],
        )?;
        transaction.commit()?;
        Ok(Written { change, rows, gone })
    }

    /// Deletes the files of every deleted chat that a stop of the helper left.
    pub fn delete_files_left(&self, folder: &DataFolder) -> Result<(), StoreError> {
        let mut statement = self.connection.prepare("SELECT id FROM deleted_chat")?;
        let ids = statement.query_map([], |row| row.get::<_, String>(0))?;
        for id in ids {
            folder.delete_chat_files(&id?)?;
        }
        Ok(())
    }
}

impl DataFolder {
    /// Deletes the trace and the artefacts of a chat whose rows are gone.
    pub fn delete_chat_files(&self, chat_id: &str) -> Result<(), StoreError> {
        for folder in [self.traces().join(chat_id), self.artefacts().join(chat_id)] {
            match fs::remove_dir_all(&folder) {
                Err(error) if error.kind() != ErrorKind::NotFound => {
                    return Err(StoreError::io("delete", &folder)(error));
                }
                _ => {}
            }
        }
        Ok(())
    }
}

/// The chats that were deleted by a write after `since` and up to `last`.
pub(crate) fn deleted_between(
    connection: &Connection,
    since: i64,
    last: i64,
) -> Result<Vec<Gone>, StoreError> {
    let gone = connection
        .prepare_cached(
            "SELECT id, generation, change FROM deleted_chat WHERE change > ?1 AND change <= ?2
             ORDER BY change, id",
        )?
        .query_map((since, last), |row| {
            Ok(Gone {
                chat_id: row.get(0)?,
                generation: row.get(1)?,
                change: row.get(2)?,
            })
        })?
        .collect::<Result<Vec<Gone>, rusqlite::Error>>()?;
    Ok(gone)
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;
    use crate::tables::TABLES;
    use crate::testing::{
        approval, chat, folder, message, patch, queued_prompt, segment, summary, tool_call, turn,
    };

    /// The rows left in every table that a chat can have rows in.
    fn rows_left(database: &Database) -> Vec<(&'static str, i64)> {
        let count = |table: &'static str| {
            let sql = format!("SELECT COUNT(*) FROM {table}");
            let count = database.connection.query_row(&sql, [], |row| row.get(0));
            (table, count.unwrap())
        };
        let tables = TABLES.map(Table::name).into_iter();
        let all = tables.chain(["queued_prompt"]).map(count);
        all.filter(|(_, count)| *count > 0).collect()
    }

    /// A chat with a row in every table, and a child that its turn started.
    fn chat_with_everything(id: &str) -> Vec<jdesk_core::record::Patch> {
        let own = |name: &str| format!("{id}-{name}");
        let (segment_id, turn_id, artefact_id) = (own("segment"), own("turn"), own("artefact"));
        vec![
            chat(id, 1),
            segment(&segment_id, id, 1),
            patch(
                Table::Segment,
                &segment_id,
                json!({ "session_id": own("session") }),
            ),
            turn(&turn_id, &segment_id, 1),
            patch(
                Table::Subagent,
                &own("subagent"),
                json!({ "chat_id": id, "turn_id": turn_id, "state": "idle", "started_at": 1 }),
            ),
            message(&own("message"), id, &turn_id, 1),
            tool_call(&own("call"), id, &turn_id, 2),
            approval(&own("approval"), id, &turn_id, 3),
            patch(
                Table::Question,
                &own("question"),
                json!({ "chat_id": id, "turn_id": turn_id, "position": 4, "request_id": 1, "options": {}, "asked_at": 1 }),
            ),
            summary(&own("summary"), id),
            patch(Table::Usage, &own("usage"), json!({ "turn_id": turn_id })),
            queued_prompt(&own("waiting"), id, 1),
            patch(
                Table::Artefact,
                &artefact_id,
                json!({ "chat_id": id, "path": "a.md", "kind": "markdown", "created_at": 1 }),
            ),
        ]
    }

    #[test]
    fn a_deleted_chat_leaves_no_row_and_takes_its_children_with_it() {
        let parent = tempfile::tempdir().unwrap();
        let folder = folder(&parent);
        let mut database = Database::open(&folder).unwrap();
        for id in ["one", "child", "other"] {
            database.write(&chat_with_everything(id)).unwrap();
        }
        let started_by = json!({ "parent_chat_id": "one", "parent_turn_id": "one-turn" });
        database
            .write(&[patch(Table::Chat, "child", started_by)])
            .unwrap();
        let mut reader = Reader::open(&folder).unwrap();
        assert_eq!(reader.family("one").unwrap(), ["one", "child"]);
        let before = reader.change().unwrap();

        let written = database.delete_chat("one").unwrap();

        let gone: Vec<&str> = written
            .gone
            .iter()
            .map(|gone| gone.chat_id.as_str())
            .collect();
        assert_eq!(gone, ["child", "one"]);
        assert!(rows_left(&database).iter().all(|(_, count)| *count == 1));
        assert_eq!(rows_left(&database).len(), 12);
        // A client that was away hears of it too.
        let missed = reader.changes(before, 10).unwrap();
        assert_eq!((missed.gone, missed.change), (written.gone, before + 1));
        assert_eq!(reader.changes(before + 1, 10).unwrap().gone, []);
        let sessions: i64 = database
            .connection
            .query_row("SELECT COUNT(*) FROM deleted_session", [], |row| row.get(0))
            .unwrap();
        assert_eq!(sessions, 2);
    }

    #[test]
    fn the_files_of_a_deleted_chat_that_are_left_go_at_the_next_start() {
        let parent = tempfile::tempdir().unwrap();
        let folder = folder(&parent);
        let mut database = Database::open(&folder).unwrap();
        database.write(&[chat("one", 1), chat("two", 1)]).unwrap();
        for id in ["one", "two"] {
            fs::create_dir_all(folder.traces().join(id)).unwrap();
            fs::write(folder.open_chat_artefacts(id).unwrap().join("a.md"), "").unwrap();
        }
        database.delete_chat("one").unwrap();
        database.delete_files_left(&folder).unwrap();
        for place in [folder.traces(), folder.artefacts()] {
            assert!(!place.join("one").exists());
            assert!(place.join("two").exists());
        }
        // It can be done again.
        database.delete_files_left(&folder).unwrap();
    }
}
