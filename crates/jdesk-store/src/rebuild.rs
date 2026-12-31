//! Puts the rows that a chat's trace makes in the place of the ones it has.
//!
//! The new rows are made in a database of their own first. So the chat keeps its old rows until every new one is there,
//! and the live chats are held up only while the rows change places.

use std::collections::HashMap;
use std::fs;
use std::path::PathBuf;
use std::sync::Arc;

use jdesk_core::api::Gone;
use jdesk_core::change::RecordWrite;
use jdesk_core::record::{Chat, Patch, Question, Row, Segment, SegmentSource, Table};
use jdesk_core::replay::Recorded;
use rusqlite::Connection;
use serde_json::{Map, Value, json};

use crate::backup::copy_before_change;
use crate::content::{add_row, named_hashes};
use crate::tables::{columns, read_rows};
use crate::write::{change_number, set_change_number};
use crate::{ContentStore, DataFolder, Database, Reader, RecordWriter, StoreError, Written};

/// The tables that a rebuild fills. A row points only at rows of the tables before its own.
const REBUILT_TABLES: [Table; 7] = [
    Table::Turn,
    Table::Subagent,
    Table::ToolCall,
    Table::Message,
    Table::Approval,
    Table::Question,
    Table::Usage,
];

/// A chat that can be rebuilt, with what its trace does not hold.
#[derive(Debug, Clone)]
pub struct RebuildSource {
    pub chat: Chat,
    /// In order.
    pub segments: Vec<Segment>,
    /// The messages that the user sent, by ID. The trace has their text only in the form that the agent got.
    prompts: HashMap<String, Row>,
    /// What became of each question that stood, by its ID. The user can answer one while the chat sleeps, and the trace
    /// then says nothing of it.
    standing_questions: HashMap<String, Question>,
}

/// The new rows of a chat, in a database file of their own. The file goes when this is dropped.
#[derive(Debug)]
pub struct RebuiltChat {
    chat_id: String,
    file: PathBuf,
}

impl Drop for RebuiltChat {
    fn drop(&mut self) {
        // One that stays is deleted at the helper's next start.
        let _ = fs::remove_file(&self.file);
    }
}

impl Reader {
    /// Reads what a rebuild starts from. `None` when there is no such chat.
    /// Fails for a chat with a part that has no trace: lines of it are gone, or it came from outside.
    pub fn rebuild_source(&mut self, chat_id: &str) -> Result<Option<RebuildSource>, StoreError> {
        let snapshot = self.connection.transaction()?;
        let chat = read_rows(&snapshot, Table::Chat, "WHERE id = ?1", [chat_id])?.pop();
        let Some(Row::Chat(chat)) = chat else {
            return Ok(None);
        };
        let of_chat = "WHERE chat_id = ?1 ORDER BY position";
        let segments: Vec<Segment> = read_rows(&snapshot, Table::Segment, of_chat, [chat_id])?
            .into_iter()
            .filter_map(|row| match row {
                Row::Segment(segment) => Some(segment),
                _ => None,
            })
            .collect();
        let is_all_live = segments
            .iter()
            .all(|segment| segment.source == SegmentSource::Live);
        if !chat.trace_whole || !is_all_live {
            return Err(StoreError::TraceNotWhole(chat_id.to_string()));
        }
        let of_user = "WHERE chat_id = ?1 AND role = 'user' AND subagent_id IS NULL";
        let prompts = read_rows(&snapshot, Table::Message, of_user, [chat_id])?
            .into_iter()
            .filter_map(|row| match &row {
                Row::Message(message) => Some((message.id.clone(), row)),
                _ => None,
            })
            .collect();
        let standing = "WHERE chat_id = ?1 AND request_id IS NULL";
        let standing_questions = read_rows(&snapshot, Table::Question, standing, [chat_id])?
            .into_iter()
            .filter_map(|row| match row {
                Row::Question(question) => Some((question.id.clone(), question)),
                _ => None,
            })
            .collect();
        Ok(Some(RebuildSource {
            chat,
            segments,
            prompts,
            standing_questions,
        }))
    }
}

impl RebuildSource {
    /// Makes the new rows out of what a replay of the trace wrote.
    pub fn build(
        &self,
        folder: &DataFolder,
        contents: &Arc<ContentStore>,
        recorded: Vec<Recorded>,
    ) -> Result<RebuiltChat, StoreError> {
        let rebuilt = RebuiltChat {
            chat_id: self.chat.id.clone(),
            file: folder.spool().join(format!("{}.sqlite", self.chat.id)),
        };
        if rebuilt.file.exists() {
            fs::remove_file(&rebuilt.file).map_err(StoreError::io("delete", &rebuilt.file))?;
        }
        let mut database = Database::open_scratch(&rebuilt.file)?;
        database.write(&self.parents())?;
        for row in self.prompts.values() {
            for hash in named_hashes(row) {
                // The main database has its size and its time already, and keeps them.
                add_row(&database, hash, 0, 0)?;
            }
        }
        let mut writer = RecordWriter::new(Arc::clone(contents));
        for Recorded { at, writes } in recorded {
            let mut kept = Vec::new();
            for write in writes {
                kept.extend(self.keep(write)?);
            }
            writer.apply(&mut database, kept, at)?;
        }
        self.keep_answers(&mut database)?;
        Ok(rebuilt)
    }

    fn keep_answers(&self, database: &mut Database) -> Result<(), StoreError> {
        let standing = "WHERE request_id IS NULL";
        for row in read_rows(&database.connection, Table::Question, standing, [])? {
            let Row::Question(question) = row else {
                continue;
            };
            if let Some(kept) = self.standing_questions.get(&question.id) {
                let fields = json!({ "answer": kept.answer, "answered_at": kept.answered_at });
                database.write(&[patch(Table::Question, &question.id, fields)])?;
            }
        }
        Ok(())
    }

    /// The chat and its segments, with only what other rows need of them.
    fn parents(&self) -> Vec<Patch> {
        let chat = json!({
            "folder": self.chat.folder,
            "origin": self.chat.origin,
            "created_at": self.chat.created_at,
            "last_activity_at": self.chat.last_activity_at,
        });
        let segments = self.segments.iter().map(|segment| {
            let fields = json!({
                "chat_id": segment.chat_id,
                "position": segment.position,
                "agent": segment.agent,
                "source": segment.source,
                "started_at": segment.started_at,
            });
            patch(Table::Segment, &segment.id, fields)
        });
        let chat = patch(Table::Chat, &self.chat.id, chat);
        std::iter::once(chat).chain(segments).collect()
    }

    /// Leaves out what is not the chat's own past: its queue, the user's choices, and the newest figures of a plan.
    fn keep(&self, write: RecordWrite) -> Result<Option<RecordWrite>, StoreError> {
        let kept = match write {
            RecordWrite::Row(patch) => {
                let names: &[&str] = match patch.table {
                    Table::Chat => &["title", "activity"],
                    Table::Segment => &["options", "commands", "extra"],
                    _ => return Ok(Some(RecordWrite::Row(patch))),
                };
                let mut patch = patch;
                patch
                    .fields
                    .retain(|name, _| names.contains(&name.as_str()));
                if patch.fields.is_empty() {
                    return Ok(None);
                }
                RecordWrite::Row(patch)
            }
            RecordWrite::TakePrompt { prompt_id, message } => {
                RecordWrite::Row(self.prompt_message(&prompt_id, message)?)
            }
            // A summary is not made again.
            RecordWrite::SaveSummary { .. }
            | RecordWrite::DropPrompt { .. }
            | RecordWrite::Quota { .. }
            | RecordWrite::Account { .. } => return Ok(None),
            other => other,
        };
        Ok(Some(kept))
    }

    fn prompt_message(&self, prompt_id: &str, mut message: Patch) -> Result<Patch, StoreError> {
        let Some(Row::Message(sent)) = self.prompts.get(&message.id) else {
            return Err(StoreError::PromptMissing(prompt_id.to_string()));
        };
        let sent = json!({
            "text": sent.text,
            "text_bytes": sent.text_bytes,
            "content_hash": sent.content_hash,
            "attachments": sent.attachments,
        });
        message.fields.extend(into_fields(sent));
        Ok(message)
    }
}

impl Database {
    /// Copies the whole database inside the data folder. Call it before `replace_chat`.
    pub fn copy_before_rebuild(&self, folder: &DataFolder) -> Result<PathBuf, StoreError> {
        copy_before_change(&self.connection, folder, "rebuild")
    }

    /// Puts the new rows in the place of the chat's old ones, all or none, and raises the chat's generation.
    /// The chat must be asleep.
    pub fn replace_chat(&mut self, rebuilt: &RebuiltChat) -> Result<Written, StoreError> {
        let file = rebuilt.file.display().to_string();
        self.with_rebuilt(&file, |database| database.swap_rows(&rebuilt.chat_id))
    }

    /// Attaches the file as `rebuilt` while `work` runs.
    pub(crate) fn with_rebuilt(
        &mut self,
        file: &str,
        work: impl FnOnce(&mut Database) -> Result<Written, StoreError>,
    ) -> Result<Written, StoreError> {
        self.connection
            .execute("ATTACH DATABASE ?1 AS rebuilt", [file])?;
        let written = work(self);
        // It fails only when the work has left a transaction open, and then that error is the one to tell.
        let detached = self.connection.execute("DETACH DATABASE rebuilt", []);
        let written = written?;
        detached?;
        Ok(written)
    }

    fn swap_rows(&mut self, chat_id: &str) -> Result<Written, StoreError> {
        let transaction = self.connection.transaction()?;
        // The versions of artefacts point at turns that are gone for a moment.
        transaction.pragma_update(None, "defer_foreign_keys", true)?;
        let change = change_number(&transaction)? + 1;
        for table in REBUILT_TABLES.into_iter().rev() {
            let name = table.name();
            let of_chat = match table {
                Table::Turn => "segment_id IN (SELECT id FROM main.segment WHERE chat_id = ?1)",
                Table::Usage => {
                    "turn_id IN (SELECT turn.id FROM main.turn JOIN main.segment ON segment.id = turn.segment_id
                     WHERE segment.chat_id = ?1)"
                }
                _ => "chat_id = ?1",
            };
            transaction.execute(
                &format!("DELETE FROM main.{name} WHERE {of_chat}"),
                [chat_id],
            )?;
        }
        add_rebuilt_rows(&transaction, change)?;
        // A turn that the agent started may have another ID now.
        transaction.execute(
            "UPDATE main.artefact_version SET turn_id = NULL, change = ?2
             WHERE turn_id NOT IN (SELECT id FROM main.turn)
             AND artefact_id IN (SELECT id FROM main.artefact WHERE chat_id = ?1)",
            (chat_id, change),
        )?;
        transaction.execute(
            "UPDATE main.chat SET parent_turn_id = NULL, change = ?1
             WHERE parent_turn_id NOT IN (SELECT id FROM main.turn)",
            [change],
        )?;
        transaction.execute(
            "UPDATE main.segment AS old SET change = ?2,
               options = COALESCE(new.options, old.options),
               commands = COALESCE(old.commands, new.commands),
               extra = new.extra
             FROM rebuilt.segment AS new WHERE new.id = old.id AND old.chat_id = ?1",
            (chat_id, change),
        )?;
        transaction.execute(
            "UPDATE main.chat AS old SET change = ?2, generation = old.generation + 1,
               title = new.title, activity = new.activity
             FROM rebuilt.chat AS new WHERE new.id = old.id AND old.id = ?1",
            (chat_id, change),
        )?;
        set_change_number(&transaction, change)?;

        let mut rows = read_rows(&transaction, Table::Chat, "WHERE id = ?1", [chat_id])?;
        let gone = rows
            .iter()
            .filter_map(|row| match row {
                Row::Chat(chat) => Some(Gone {
                    chat_id: chat.id.clone(),
                    generation: chat.generation,
                    change,
                }),
                _ => None,
            })
            .collect();
        rows.extend(read_rows(
            &transaction,
            Table::Segment,
            "WHERE chat_id = ?1",
            [chat_id],
        )?);
        transaction.commit()?;
        Ok(Written { change, rows, gone })
    }
}

/// Copies every row of a chat's thread from the attached database, with the content files that they name.
pub(crate) fn add_rebuilt_rows(connection: &Connection, change: i64) -> Result<(), StoreError> {
    connection.execute(
        "INSERT OR IGNORE INTO main.content (hash, size, first_seen)
         SELECT hash, size, first_seen FROM rebuilt.content",
        [],
    )?;
    for table in REBUILT_TABLES {
        let name = table.name();
        let names: Vec<&str> = columns(table).iter().map(|(column, _)| *column).collect();
        let names = names.join(", ");
        connection.execute(
            &format!(
                "INSERT INTO main.{name} (id, change, {names}) SELECT id, ?1, {names} FROM rebuilt.{name}"
            ),
            [change],
        )?;
    }
    Ok(())
}

fn patch(table: Table, id: &str, fields: Value) -> Patch {
    Patch {
        table,
        id: id.to_string(),
        fields: into_fields(fields),
    }
}

fn into_fields(value: Value) -> Map<String, Value> {
    match value {
        Value::Object(fields) => fields,
        _ => Map::new(),
    }
}
