//! Full-text search over what the user and the agents said.
//!
//! The index is a database file of its own beside the record, attached to the connection that writes. Triggers change it
//! in the same write as the messages. It holds nothing that the record does not have, so it is made again when it is
//! missing or broken, and no backup has it.

use std::fs;
use std::io::ErrorKind;
use std::path::PathBuf;

use jdesk_core::api::{SearchFindReply, SearchHit, SearchResult, SnippetPiece};
use jdesk_core::record::Agent;
use jdesk_core::secrets::hide_secrets;
use rusqlite::functions::FunctionFlags;
use rusqlite::{Connection, ErrorCode, Row as SQLRow};
use serde_json::Value;

use crate::write::change_number;
use crate::{DataFolder, Database, Reader, StoreError};

/// Goes up when the index has to be made anew, such as for another way to split a text into words.
const INDEX_VERSION: u32 = 1;
/// How many hits a chat has in a reply.
const HITS_PER_CHAT: u32 = 3;
/// How many words a snippet has, with those that match.
const SNIPPET_WORDS: u32 = 24;
/// What stands around each match in a snippet, until the snippet is cut there.
const MATCH_START: char = '\u{2}';
const MATCH_END: char = '\u{3}';

const NEW_INDEX: &str = "
  DROP TABLE IF EXISTS search.message_search;
  DROP TABLE IF EXISTS search.search_progress;
  CREATE VIRTUAL TABLE search.message_search USING fts5 (text, tokenize = 'unicode61 remove_diacritics 2');
  -- The change number up to which the index has every message.
  CREATE TABLE search.search_progress (change INTEGER NOT NULL) STRICT;
  INSERT INTO search.search_progress VALUES (0);";

/// A message has the same `rowid` in both files. One that is still being written is left out, because each new piece
/// would index the whole of it again.
const TRIGGERS: &str = "
  CREATE TEMP TRIGGER message_added AFTER INSERT ON main.message
    WHEN new.final AND new.role IN ('user', 'agent') BEGIN
      DELETE FROM message_search WHERE rowid = new.rowid;
      INSERT INTO message_search (rowid, text) VALUES (new.rowid, hide_secrets(new.text));
      UPDATE search_progress SET change = new.change;
    END;
  CREATE TEMP TRIGGER message_changed AFTER UPDATE OF text, final ON main.message
    WHEN new.final AND new.role IN ('user', 'agent') BEGIN
      DELETE FROM message_search WHERE rowid = new.rowid;
      INSERT INTO message_search (rowid, text) VALUES (new.rowid, hide_secrets(new.text));
      UPDATE search_progress SET change = new.change;
    END;
  CREATE TEMP TRIGGER message_removed AFTER DELETE ON main.message BEGIN
      DELETE FROM message_search WHERE rowid = old.rowid;
    END;";

/// Which chats a search looks in. The usual one leaves nothing out.
#[derive(Debug, Default)]
pub struct SearchScope {
    /// The chats in this folder are left out, as in the chat list.
    pub hidden_folder: Option<String>,
    /// Only the chats of this project.
    pub project_id: Option<String>,
    /// Only what was said in this agent's segments.
    pub agent: Option<Agent>,
}

impl Database {
    /// Attaches the index, brings it up to date and keeps it so from then on.
    pub(crate) fn open_search(&mut self, folder: &DataFolder) -> Result<(), StoreError> {
        self.connection.create_scalar_function(
            "hide_secrets",
            1,
            FunctionFlags::SQLITE_UTF8 | FunctionFlags::SQLITE_DETERMINISTIC,
            |arguments| Ok(hide_secrets(arguments.get_raw(0).as_str()?)),
        )?;
        let opened = self.attach_index(folder);
        if opened.as_ref().is_err_and(is_broken) {
            // It fails for a file that was too broken to attach.
            let _ = self.connection.execute("DETACH DATABASE search", []);
            for file in index_files(folder) {
                match fs::remove_file(&file) {
                    Err(error) if error.kind() != ErrorKind::NotFound => {
                        return Err(StoreError::io("delete", &file)(error));
                    }
                    _ => {}
                }
            }
            self.attach_index(folder)?;
        } else {
            opened?;
        }
        self.connection.execute_batch(TRIGGERS)?;
        Ok(())
    }

    fn attach_index(&mut self, folder: &DataFolder) -> Result<(), StoreError> {
        attach(&self.connection, folder)?;
        self.connection
            .pragma_update(Some("search"), "journal_mode", "WAL")?;
        self.catch_up()
    }

    /// Indexes what the index lacks. A stop between the saves of the two files leaves it behind by one write, and an older
    /// database that was put back leaves it ahead.
    fn catch_up(&mut self) -> Result<(), StoreError> {
        let transaction = self.connection.transaction()?;
        let version: u32 =
            transaction.query_row("PRAGMA search.user_version", [], |row| row.get(0))?;
        let progress: i64 = match version {
            INDEX_VERSION => {
                transaction.query_row("SELECT change FROM search_progress", [], |row| row.get(0))?
            }
            _ => 0,
        };
        let newest = change_number(&transaction)?;
        let is_new = version != INDEX_VERSION || progress > newest;
        if is_new {
            transaction.execute_batch(NEW_INDEX)?;
            transaction.pragma_update(Some("search"), "user_version", INDEX_VERSION)?;
        }
        let indexed_to = if is_new { 0 } else { progress };
        let is_behind: bool = transaction.query_row(
            "SELECT EXISTS (SELECT 1 FROM message WHERE change > ?1)
               OR EXISTS (SELECT 1 FROM deleted_chat WHERE change > ?1)",
            [indexed_to],
            |row| row.get(0),
        )?;
        if is_behind {
            transaction.execute(
                "DELETE FROM message_search WHERE rowid IN (
                   SELECT rowid FROM message WHERE change > ?1
                   UNION ALL
                   SELECT id FROM message_search_docsize WHERE id NOT IN (SELECT rowid FROM message)
                 )",
                [indexed_to],
            )?;
            transaction.execute(
                "INSERT INTO message_search (rowid, text)
                 SELECT rowid, hide_secrets(text) FROM message
                 WHERE change > ?1 AND final AND role IN ('user', 'agent')",
                [indexed_to],
            )?;
            transaction.execute("UPDATE search_progress SET change = ?1", [newest])?;
        }
        transaction.commit()?;
        Ok(())
    }
}

impl Reader {
    /// The chats in which a message has every word of the text, the latest activity first. The last word may be the start
    /// of a longer one.
    pub fn find_text(
        &mut self,
        text: &str,
        limit: u32,
        scope: &SearchScope,
    ) -> Result<SearchFindReply, StoreError> {
        let mut reply = SearchFindReply {
            results: Vec::new(),
            more: false,
        };
        let Some(wanted) = match_expression(text) else {
            return Ok(reply);
        };
        if !self.has_search {
            attach(&self.connection, &self.folder)?;
            self.has_search = true;
        }

        let snapshot = self.connection.transaction()?;
        // The helper writes the prompt that asks for a summary, not the user.
        let mut statement = snapshot.prepare_cached(
            "WITH found AS (
               SELECT message.rowid AS number, message.id, message.chat_id, message.position, message.role,
                 message.subagent_id, segment.agent, turn.started_at, chat.activity_change,
                 chat.last_activity_at,
                 ROW_NUMBER() OVER (PARTITION BY message.chat_id ORDER BY message.position DESC) AS place,
                 COUNT(*) OVER (PARTITION BY message.chat_id) AS count
               FROM message_search
               JOIN message ON message.rowid = message_search.rowid
               JOIN turn ON turn.id = message.turn_id
               JOIN segment ON segment.id = turn.segment_id
               JOIN chat ON chat.id = message.chat_id
               WHERE message_search MATCH ?1 AND NOT segment.hidden
                 AND NOT (turn.kind = 'summary' AND message.role = 'user')
                 AND (?2 IS NULL OR substr(chat.folder || '/', 1, length(?2) + 1) != ?2 || '/')
                 AND (?4 IS NULL OR chat.project_id = ?4)
                 AND (?5 IS NULL OR segment.agent = ?5)
             )
             SELECT * FROM found WHERE place <= ?3
             ORDER BY activity_change DESC, last_activity_at DESC, chat_id DESC, place",
        )?;
        let mut rows = statement.query((
            &wanted,
            &scope.hidden_folder,
            HITS_PER_CHAT,
            &scope.project_id,
            scope.agent.map(Agent::name),
        ))?;
        while let Some(row) = rows.next()? {
            let chat_id: String = row.get("chat_id")?;
            let is_new_chat = reply
                .results
                .last()
                .is_none_or(|result| result.chat_id != chat_id);
            if is_new_chat {
                if reply.results.len() == limit as usize {
                    reply.more = true;
                    break;
                }
                reply.results.push(SearchResult {
                    chat_id,
                    count: row.get("count")?,
                    hits: Vec::new(),
                });
            }
            let snippet = snippet(&snapshot, &wanted, row.get("number")?)?;
            if let Some(result) = reply.results.last_mut() {
                result.hits.push(hit(row, snippet)?);
            }
        }
        Ok(reply)
    }
}

fn attach(connection: &Connection, folder: &DataFolder) -> Result<(), StoreError> {
    let file = folder.search_file().display().to_string();
    connection.execute("ATTACH DATABASE ?1 AS search", [file])?;
    Ok(())
}

/// The index and the two files that SQLite keeps beside it.
fn index_files(folder: &DataFolder) -> [PathBuf; 3] {
    let file = folder.search_file();
    let beside = |end: &str| PathBuf::from(format!("{}{end}", file.display()));
    [beside("-wal"), beside("-shm"), file.clone()]
}

fn is_broken(error: &StoreError) -> bool {
    match error {
        StoreError::Database(error) => matches!(
            error.sqlite_error_code(),
            Some(ErrorCode::NotADatabase | ErrorCode::DatabaseCorrupt)
        ),
        _ => false,
    }
}

/// What FTS5 is asked for: each word in quotes, so that none is taken for an operator. A word such as `src/list.rs` then
/// means its parts in a row. `None` when the text has nothing to look for.
fn match_expression(text: &str) -> Option<String> {
    let words: Vec<String> = text
        .split_whitespace()
        .filter(|word| word.chars().any(char::is_alphanumeric))
        .map(|word| format!("\"{}\"", word.replace(['"', '\0'], " ")))
        .collect();
    if words.is_empty() {
        return None;
    }
    Some(format!("{} *", words.join(" AND ")))
}

fn snippet(
    connection: &Connection,
    wanted: &str,
    number: i64,
) -> Result<Vec<SnippetPiece>, StoreError> {
    let text: String = connection
        .prepare_cached(
            "SELECT snippet(message_search, 0, ?3, ?4, '…', ?5) FROM message_search
             WHERE message_search MATCH ?1 AND rowid = ?2",
        )?
        .query_row(
            (
                wanted,
                number,
                MATCH_START.to_string(),
                MATCH_END.to_string(),
                SNIPPET_WORDS,
            ),
            |row| row.get(0),
        )?;
    Ok(pieces(&text))
}

/// Cuts a snippet at the marks around each match.
fn pieces(text: &str) -> Vec<SnippetPiece> {
    let mut pieces = Vec::new();
    let mut is_match = false;
    for part in text.split([MATCH_START, MATCH_END]) {
        if !part.is_empty() {
            pieces.push(SnippetPiece {
                text: part.to_string(),
                is_match,
            });
        }
        is_match = !is_match;
    }
    pieces
}

fn hit(row: &SQLRow, snippet: Vec<SnippetPiece>) -> Result<SearchHit, StoreError> {
    let named = |name: &str| -> Result<Value, StoreError> { Ok(Value::String(row.get(name)?)) };
    Ok(SearchHit {
        message_id: row.get("id")?,
        position: row.get("position")?,
        role: serde_json::from_value(named("role")?).map_err(StoreError::BadRow)?,
        agent: serde_json::from_value(named("agent")?).map_err(StoreError::BadRow)?,
        subagent_id: row.get("subagent_id")?,
        at: row.get("started_at")?,
        snippet,
    })
}

#[cfg(test)]
mod tests {
    use jdesk_core::record::{Patch, Table};
    use proptest::prelude::*;
    use serde_json::json;

    use super::*;
    use crate::testing::{chat, folder, message, patch, segment, turn};

    /// A chat with one turn, and in it a message for each text.
    fn chat_that_says(id: &str, texts: &[&str]) -> Vec<Patch> {
        let own = |name: &str| format!("{id}-{name}");
        let mut rows = vec![
            chat(id, 1),
            segment(&own("s"), id, 1),
            turn(&own("t"), &own("s"), 1),
        ];
        for (place, text) in (1i64..).zip(texts) {
            let message_id = own(&place.to_string());
            let mut row = message(&message_id, id, &own("t"), place);
            row.fields.insert("text".to_string(), json!(text));
            row.fields.insert("final".to_string(), json!(true));
            rows.push(row);
        }
        rows
    }

    fn open(folder: &DataFolder) -> (Database, Reader) {
        let database = Database::open(folder).unwrap();
        (database, Reader::open(folder).unwrap())
    }

    /// The IDs of the messages that are found, in order.
    fn found(reader: &mut Reader, text: &str) -> Vec<String> {
        let reply = reader.find_text(text, 10, &SearchScope::default()).unwrap();
        let hits = reply.results.into_iter().flat_map(|result| result.hits);
        hits.map(|hit| hit.message_id).collect()
    }

    #[test]
    fn a_message_is_found_from_its_end_until_its_chat_is_deleted() {
        let parent = tempfile::tempdir().unwrap();
        let (mut database, mut reader) = open(&folder(&parent));
        database
            .write(&chat_that_says("one", &["The north bed"]))
            .unwrap();
        let set = |fields| [patch(Table::Message, "one-1", fields)];
        database
            .write(&set(json!({ "final": false, "text": "The south bed" })))
            .unwrap();
        assert_eq!(found(&mut reader, "south"), [""; 0]);
        database.write(&set(json!({ "final": true }))).unwrap();
        assert_eq!(found(&mut reader, "south"), ["one-1"]);
        assert_eq!(found(&mut reader, "north"), [""; 0]);

        let thought = json!({ "role": "thought", "text": "The west bed" });
        database.write(&chat_that_says("two", &["No bed"])).unwrap();
        database
            .write(&[patch(Table::Message, "two-1", thought)])
            .unwrap();
        assert_eq!(found(&mut reader, "west"), [""; 0]);
        database.delete_chat("one").unwrap();
        assert_eq!(found(&mut reader, "south"), [""; 0]);
        // The row number of the message that is gone may be used again.
        database
            .write(&chat_that_says("three", &["The south wall"]))
            .unwrap();
        assert_eq!(found(&mut reader, "south"), ["three-1"]);
    }

    #[test]
    fn every_word_has_to_be_there_and_the_last_may_be_a_start() {
        let parent = tempfile::tempdir().unwrap();
        let (mut database, mut reader) = open(&folder(&parent));
        let texts = [
            "Prune the café roses in src/garden.rs",
            "The roses AND the thorns",
        ];
        database.write(&chat_that_says("one", &texts)).unwrap();
        for (text, expected) in [
            ("roses", vec!["one-2", "one-1"]),
            ("ROSES prune", vec!["one-1"]),
            ("roses pru", vec!["one-1"]),
            ("ros prune", vec![]),
            ("cafe", vec!["one-1"]),
            ("src/garden.rs", vec!["one-1"]),
            ("garden/src", vec![]),
            ("roses and", vec!["one-2"]),
            ("roses -", vec!["one-2", "one-1"]),
            ("(\"thorns", vec!["one-2"]),
            ("", vec![]),
            (" * \" \0", vec![]),
            ("ro\0ses", vec![]),
        ] {
            assert_eq!(found(&mut reader, text), expected, "{text}");
        }
    }

    #[test]
    fn a_search_keeps_to_one_project_and_one_agent() {
        let parent = tempfile::tempdir().unwrap();
        let (mut database, mut reader) = open(&folder(&parent));
        for id in ["filed", "loose"] {
            database.write(&chat_that_says(id, &["The bed"])).unwrap();
        }
        let project = json!({ "name": "garden", "path": "/work/garden" });
        let place = json!({ "project_id": "garden" });
        database
            .write(&[
                patch(Table::Project, "garden", project),
                patch(Table::Chat, "filed", place),
                segment("filed-next", "filed", 2),
                patch(Table::Segment, "filed-next", json!({ "agent": "codex" })),
                turn("filed-turn", "filed-next", 1),
                message("filed-2", "filed", "filed-turn", 2),
                patch(
                    Table::Message,
                    "filed-2",
                    json!({ "text": "Another bed", "final": true }),
                ),
            ])
            .unwrap();
        let mut found = |project_id: Option<&str>, agent| {
            let scope = SearchScope {
                project_id: project_id.map(str::to_string),
                agent,
                hidden_folder: None,
            };
            let results = reader.find_text("bed", 10, &scope).unwrap().results;
            let hits = results.into_iter().flat_map(|result| result.hits);
            hits.map(|hit| hit.message_id).collect::<Vec<String>>()
        };
        assert_eq!(found(None, None).len(), 3);
        assert_eq!(found(Some("garden"), None), ["filed-2", "filed-1"]);
        assert_eq!(found(Some("garden"), Some(Agent::Claude)), ["filed-1"]);
        assert_eq!(found(None, Some(Agent::Codex)), ["filed-2"]);
        assert_eq!(found(Some("gone"), None), [""; 0]);
    }

    #[test]
    fn a_reply_has_the_newest_hits_of_each_chat_and_says_what_it_leaves_out() {
        let parent = tempfile::tempdir().unwrap();
        let (mut database, mut reader) = open(&folder(&parent));
        for id in ["old", "hidden", "away", "summary", "new"] {
            let texts = ["bed one", "bed two", "bed three", "bed four"];
            database.write(&chat_that_says(id, &texts)).unwrap();
        }
        database
            .write(&[
                patch(Table::Segment, "hidden-s", json!({ "hidden": true })),
                patch(Table::Chat, "away", json!({ "folder": "/work/scratch/a" })),
                patch(Table::Turn, "summary-t", json!({ "kind": "summary" })),
                patch(Table::Message, "summary-1", json!({ "role": "user" })),
            ])
            .unwrap();

        let mut find = |limit| {
            let scope = SearchScope {
                hidden_folder: Some("/work/scratch".to_string()),
                ..SearchScope::default()
            };
            let reply = reader.find_text("bed", limit, &scope);
            let reply = reply.unwrap();
            let chats: Vec<(String, i64)> = reply
                .results
                .iter()
                .map(|result| (result.chat_id.clone(), result.count))
                .collect();
            (chats, reply)
        };
        let (chats, reply) = find(10);
        let counted = |id: &str, count: i64| (id.to_string(), count);
        assert_eq!(
            chats,
            [counted("new", 4), counted("summary", 3), counted("old", 4)]
        );
        assert!(!reply.more);
        let hits = &reply.results[0].hits;
        let positions: Vec<i64> = hits.iter().map(|hit| hit.position).collect();
        assert_eq!(positions, [4, 3, 2]);
        let piece = |text: &str, is_match: bool| SnippetPiece {
            text: text.to_string(),
            is_match,
        };
        assert_eq!(hits[0].snippet, [piece("bed", true), piece(" four", false)]);
        let (chats, reply) = find(1);
        assert_eq!((chats.len(), reply.more), (1, true));
    }

    #[test]
    fn a_secret_is_not_in_the_index() {
        let parent = tempfile::tempdir().unwrap();
        let folder = folder(&parent);
        let (mut database, mut reader) = open(&folder);
        let texts = ["The JAR_TOKEN=abc123def is set for the jars"];
        database.write(&chat_that_says("one", &texts)).unwrap();
        // A reply gets its text after its row.
        database
            .write(&chat_that_says("two", &["Nothing yet"]))
            .unwrap();
        let fields = json!({ "text": "PLUM_TOKEN=abc123def" });
        database
            .write(&[patch(Table::Message, "two-1", fields)])
            .unwrap();
        assert_eq!(found(&mut reader, "abc123def"), [""; 0]);
        let reply = reader
            .find_text("jars", 10, &SearchScope::default())
            .unwrap();
        let text: String = reply.results[0].hits[0]
            .snippet
            .iter()
            .map(|piece| piece.text.as_str())
            .collect();
        assert_eq!(text, "The JAR_TOKEN=[secret hidden] is set for the jars");
        for file in index_files(&folder) {
            let bytes = fs::read(file).unwrap();
            assert!(!bytes.windows(9).any(|part| part == b"abc123def"));
        }
    }

    #[test]
    fn an_index_that_is_missing_broken_behind_or_ahead_is_put_right() {
        let parent = tempfile::tempdir().unwrap();
        let folder = folder(&parent);
        let (mut database, _) = open(&folder);
        database.write(&chat_that_says("one", &["A bed"])).unwrap();
        drop(database);

        let remove = || index_files(&folder).map(|file| fs::remove_file(file).ok());
        remove();
        let (database, mut reader) = open(&folder);
        assert_eq!(found(&mut reader, "bed"), ["one-1"]);
        drop((database, reader));

        remove();
        fs::write(folder.search_file(), "x".repeat(8192)).unwrap();
        let (database, mut reader) = open(&folder);
        assert_eq!(found(&mut reader, "bed"), ["one-1"]);
        drop((database, reader));

        // Writes of which the index has nothing, as after a stop between the saves of the two files.
        let mut alone = Database {
            connection: Connection::open(folder.database_file()).unwrap(),
        };
        alone
            .write(&chat_that_says("two", &["Another bed"]))
            .unwrap();
        alone.delete_chat("one").unwrap();
        drop(alone);
        let (database, mut reader) = open(&folder);
        assert_eq!(found(&mut reader, "bed"), ["two-1"]);
        let indexed = |database: &Database| -> i64 {
            let sql = "SELECT COUNT(*) FROM message_search_docsize";
            let count = database.connection.query_row(sql, [], |row| row.get(0));
            count.unwrap()
        };
        assert_eq!(indexed(&database), 1);

        // An older database that was put back.
        database
            .connection
            .execute_batch("DELETE FROM message_search; UPDATE search_progress SET change = 999;")
            .unwrap();
        drop((database, reader));
        let (database, mut reader) = open(&folder);
        assert_eq!(found(&mut reader, "bed"), ["two-1"]);
        database.check().unwrap();
    }

    proptest! {
        #![proptest_config(ProptestConfig::with_cases(64))]

        #[test]
        fn any_text_can_be_looked_for_and_a_message_is_found_by_its_own(
            text in "[a-zA-Zà-ü0-9 _.:/'\"()*^+-]{0,40}",
            other in any::<String>(),
        ) {
            let parent = tempfile::tempdir().unwrap();
            let (mut database, mut reader) = open(&folder(&parent));
            database.write(&chat_that_says("one", &[&text])).unwrap();
            let is_found = !found(&mut reader, &text).is_empty();
            prop_assert_eq!(is_found, match_expression(&text).is_some());
            // FTS5 takes it, whatever is in it.
            found(&mut reader, &other);
        }
    }
}
