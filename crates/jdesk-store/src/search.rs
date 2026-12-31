//! Full-text search over what the user and the agents said.
//!
//! The index is a database file of its own beside the record, attached to the connection that writes. Triggers change it
//! in the same write as the messages. It holds nothing that the record does not have, so it is made again when it is
//! missing or broken, and no backup has it.

use std::collections::HashMap;
use std::fs;
use std::io::ErrorKind;
use std::path::PathBuf;

use jdesk_core::api::{SearchFindReply, SearchHit, SearchResult, SnippetPiece};
use jdesk_core::record::Agent;
use jdesk_core::secrets::hide_secrets;
use rusqlite::functions::FunctionFlags;
use rusqlite::{Connection, ErrorCode, Row as SQLRow, named_params};
use serde_json::Value;

use crate::write::change_number;
use crate::{DataFolder, Database, Reader, StoreError};

/// Goes up when the index has to be made anew, such as for another way to split a text into words.
const INDEX_VERSION: u32 = 1;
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
    /// Only the messages of the turns that started at this time or later, in UTC milliseconds.
    pub since: Option<i64>,
}

/// The messages of the user and of the agents that a search may give. The helper writes the prompt that asks for a
/// summary, not the user.
const MESSAGES_IN_SCOPE: &str = "
  JOIN turn ON turn.id = message.turn_id
  JOIN segment ON segment.id = turn.segment_id
  WHERE message.chat_id = chat.id AND NOT segment.hidden
    AND NOT (turn.kind = 'summary' AND message.role = 'user')
    AND (:agent IS NULL OR segment.agent = :agent)
    AND (:since IS NULL OR turn.started_at >= :since)";
const CHATS_IN_SCOPE: &str = "
    (:hidden_folder IS NULL OR substr(chat.folder || '/', 1, length(:hidden_folder) + 1) != :hidden_folder || '/')
    AND (:project_id IS NULL OR chat.project_id = :project_id)";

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
    /// The chats in which a message has every word of the text, each with the message that fits best, and the newest of
    /// these messages first. The last word may be the start of a longer one. An empty text gives the last message of
    /// each chat.
    pub fn find_text(
        &mut self,
        text: &str,
        limit: u32,
        scope: &SearchScope,
    ) -> Result<SearchFindReply, StoreError> {
        let wanted = match_expression(text);
        if wanted.is_none() && !text.trim().is_empty() {
            return Ok(SearchFindReply {
                results: Vec::new(),
                total: 0,
            });
        }
        if !self.has_search {
            attach(&self.connection, &self.folder)?;
            self.has_search = true;
        }

        let snapshot = self.connection.transaction()?;
        let found = match wanted {
            Some(_) => matching_messages(),
            None => last_messages(),
        };
        let mut statement = snapshot.prepare_cached(&format!(
            "WITH found AS ({found})
             SELECT message.id, message.chat_id, message.position, message.role, message.subagent_id,
               segment.agent, found.number, found.started_at, found.count, found.total
             FROM (
               SELECT *, COUNT(*) OVER () AS total FROM found WHERE place = 1
               ORDER BY started_at DESC, chat_id DESC LIMIT :limit
             ) AS found
             JOIN message ON message.rowid = found.number
             JOIN turn ON turn.id = message.turn_id
             JOIN segment ON segment.id = turn.segment_id
             ORDER BY found.started_at DESC, found.chat_id DESC"
        ))?;
        let mut rows = statement.query(named_params! {
            ":wanted": wanted,
            ":hidden_folder": scope.hidden_folder,
            ":project_id": scope.project_id,
            ":agent": scope.agent.map(Agent::name),
            ":since": scope.since,
            ":limit": limit,
        })?;
        let mut reply = SearchFindReply {
            results: Vec::new(),
            total: 0,
        };
        let mut numbers: Vec<i64> = Vec::new();
        while let Some(row) = rows.next()? {
            reply.total = row.get("total")?;
            numbers.push(row.get("number")?);
            reply.results.push(SearchResult {
                chat_id: row.get("chat_id")?,
                count: row.get("count")?,
                hit: hit(row)?,
            });
        }
        let mut snippets = match &wanted {
            Some(wanted) => matching_snippets(&snapshot, wanted, &numbers)?,
            None => first_words(&snapshot, &numbers)?,
        };
        // The index is a file of its own, which can be saved a moment after the rows, so it may lack a message.
        for (number, result) in numbers.iter().zip(&mut reply.results) {
            result.hit.snippet = snippets.remove(number).unwrap_or_default();
        }
        Ok(reply)
    }
}

/// The messages that match. The one that fits best is in the first `place` of its chat.
fn matching_messages() -> String {
    format!(
        "SELECT message.rowid AS number, message.chat_id, turn.started_at,
           ROW_NUMBER() OVER (
             PARTITION BY message.chat_id ORDER BY message_search.rank, message.position DESC
           ) AS place,
           COUNT(*) OVER (PARTITION BY message.chat_id) AS count
         FROM message_search
         JOIN message ON message.rowid = message_search.rowid
         JOIN chat ON chat.id = message.chat_id
         {MESSAGES_IN_SCOPE} AND {CHATS_IN_SCOPE} AND message_search MATCH :wanted"
    )
}

/// The last message of each chat.
fn last_messages() -> String {
    format!(
        "SELECT last.rowid AS number, last.chat_id, turn.started_at, 1 AS place, 1 AS count
         FROM chat
         JOIN message AS last ON last.rowid = (
           SELECT message.rowid FROM message
           {MESSAGES_IN_SCOPE} AND message.final AND message.role IN ('user', 'agent')
           ORDER BY message.position DESC LIMIT 1
         )
         JOIN turn ON turn.id = last.turn_id
         WHERE {CHATS_IN_SCOPE} AND :wanted IS NULL"
    )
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

/// The snippets of messages, by the number of each.
type Snippets = HashMap<i64, Vec<SnippetPiece>>;

/// The words around the first matches of each message. The index has the text with its secrets hidden.
fn matching_snippets(
    connection: &Connection,
    wanted: &str,
    numbers: &[i64],
) -> Result<Snippets, StoreError> {
    // The plus keeps SQLite from looking up the text again for each message, which is slow for a short or a common word.
    let mut statement = connection.prepare_cached(
        "SELECT rowid, snippet(message_search, 0, ?3, ?4, '…', ?5) FROM message_search
         WHERE message_search MATCH ?1 AND +rowid IN (SELECT value FROM json_each(?2))",
    )?;
    let mut rows = statement.query((
        wanted,
        Value::from(numbers).to_string(),
        MATCH_START.to_string(),
        MATCH_END.to_string(),
        SNIPPET_WORDS,
    ))?;
    let mut snippets = Snippets::new();
    while let Some(row) = rows.next()? {
        snippets.insert(row.get(0)?, pieces(&row.get::<_, String>(1)?));
    }
    Ok(snippets)
}

/// The start of each message, with its secrets hidden.
fn first_words(connection: &Connection, numbers: &[i64]) -> Result<Snippets, StoreError> {
    let mut statement = connection.prepare_cached(
        "SELECT rowid, text FROM message_search WHERE rowid IN (SELECT value FROM json_each(?1))",
    )?;
    let mut rows = statement.query([Value::from(numbers).to_string()])?;
    let mut snippets = Snippets::new();
    while let Some(row) = rows.next()? {
        let text: String = row.get(1)?;
        let mut words = text.split_whitespace();
        let start: Vec<&str> = words.by_ref().take(SNIPPET_WORDS as usize).collect();
        let end = if words.next().is_some() { "…" } else { "" };
        let piece = SnippetPiece {
            text: format!("{}{end}", start.join(" ")),
            is_match: false,
        };
        snippets.insert(row.get(0)?, vec![piece]);
    }
    Ok(snippets)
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

/// A message that was found, with no snippet yet.
fn hit(row: &SQLRow) -> Result<SearchHit, StoreError> {
    let named = |name: &str| -> Result<Value, StoreError> { Ok(Value::String(row.get(name)?)) };
    Ok(SearchHit {
        message_id: row.get("id")?,
        position: row.get("position")?,
        role: serde_json::from_value(named("role")?).map_err(StoreError::BadRow)?,
        agent: serde_json::from_value(named("agent")?).map_err(StoreError::BadRow)?,
        subagent_id: row.get("subagent_id")?,
        at: row.get("started_at")?,
        snippet: Vec::new(),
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
        let hits = reply.results.into_iter().map(|result| result.hit);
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
        for (id, text) in ["one", "two"].into_iter().zip(texts) {
            database.write(&chat_that_says(id, &[text])).unwrap();
        }
        for (text, expected) in [
            ("roses", vec!["two-1", "one-1"]),
            ("ROSES prune", vec!["one-1"]),
            ("roses pru", vec!["one-1"]),
            ("ros prune", vec![]),
            ("cafe", vec!["one-1"]),
            ("src/garden.rs", vec!["one-1"]),
            ("garden/src", vec![]),
            ("roses and", vec!["two-1"]),
            ("roses -", vec!["two-1", "one-1"]),
            ("(\"thorns", vec!["two-1"]),
            ("", vec!["two-1", "one-1"]),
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
                ..SearchScope::default()
            };
            let results = reader.find_text("bed", 10, &scope).unwrap().results;
            let hits = results.into_iter().map(|result| result.hit);
            hits.map(|hit| hit.message_id).collect::<Vec<String>>()
        };
        assert_eq!(found(None, None), ["loose-1", "filed-2"]);
        assert_eq!(found(Some("garden"), None), ["filed-2"]);
        assert_eq!(found(Some("garden"), Some(Agent::Claude)), ["filed-1"]);
        assert_eq!(found(None, Some(Agent::Codex)), ["filed-2"]);
        assert_eq!(found(Some("gone"), None), [""; 0]);
    }

    #[test]
    fn a_reply_has_the_best_hit_of_each_chat_and_counts_what_it_leaves_out() {
        let parent = tempfile::tempdir().unwrap();
        let (mut database, mut reader) = open(&folder(&parent));
        for id in ["old", "hidden", "away", "summary", "new"] {
            let texts = [
                "bed one",
                "a long way round to the bed",
                "bed three",
                "wall",
            ];
            database.write(&chat_that_says(id, &texts)).unwrap();
        }
        database
            .write(&[
                patch(Table::Segment, "hidden-s", json!({ "hidden": true })),
                patch(Table::Chat, "away", json!({ "folder": "/work/scratch/a" })),
                patch(Table::Turn, "summary-t", json!({ "kind": "summary" })),
                patch(Table::Message, "summary-3", json!({ "role": "user" })),
                patch(Table::Turn, "new-t", json!({ "started_at": 3 })),
                patch(Table::Turn, "summary-t", json!({ "started_at": 2 })),
            ])
            .unwrap();

        let mut find = |text, limit, since| {
            let scope = SearchScope {
                hidden_folder: Some("/work/scratch".to_string()),
                since,
                ..SearchScope::default()
            };
            let reply = reader.find_text(text, limit, &scope).unwrap();
            let hits: Vec<(String, i64)> = reply
                .results
                .iter()
                .map(|result| (result.hit.message_id.clone(), result.count))
                .collect();
            (hits, reply)
        };
        let counted = |id: &str, count: i64| (id.to_string(), count);
        let (hits, reply) = find("bed", 10, None);
        assert_eq!(
            hits,
            [
                counted("new-3", 3),
                counted("summary-1", 2),
                counted("old-3", 3)
            ]
        );
        assert_eq!(reply.total, 3);
        let piece = |text: &str, is_match: bool| SnippetPiece {
            text: text.to_string(),
            is_match,
        };
        assert_eq!(
            reply.results[0].hit.snippet,
            [piece("bed", true), piece(" three", false)]
        );
        let (hits, reply) = find("bed", 1, None);
        assert_eq!((hits.len(), reply.total), (1, 3));
        let (hits, reply) = find("bed", 10, Some(3));
        assert_eq!((hits, reply.total), (vec![counted("new-3", 3)], 1));

        let (hits, reply) = find("", 2, None);
        assert_eq!(hits, [counted("new-4", 1), counted("summary-4", 1)]);
        assert_eq!(reply.total, 3);
        assert_eq!(reply.results[0].hit.snippet, [piece("wall", false)]);
        let (hits, _) = find(" ", 10, Some(3));
        assert_eq!(hits, [counted("new-4", 1)]);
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
        let text: String = reply.results[0]
            .hit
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
            let is_empty = text.trim().is_empty();
            prop_assert_eq!(is_found, is_empty || match_expression(&text).is_some());
            // FTS5 takes it, whatever is in it.
            found(&mut reader, &other);
        }
    }
}
