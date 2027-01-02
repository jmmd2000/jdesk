//! Carries out what the chat logic asks of the record, and moves large content out of the rows.

use std::collections::{BTreeMap, HashMap};
use std::fs;
use std::path::PathBuf;
use std::sync::Arc;

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use jdesk_core::api::Stream;
use jdesk_core::attachment::{Attachment, image_type};
use jdesk_core::change::{Image, RecordWrite, WholeDiff};
use jdesk_core::record::{FileDiff, HoldReason, Patch, Row, Table};
use rusqlite::OptionalExtension;
use serde_json::{Map, Value, json};

use crate::content::{LARGEST_FIELD, preview};
use crate::diff::{FirstLines, unified_diff};
use crate::growing::{GrowingText, whole_text_fields};
use crate::tables::read_rows;
use crate::write::LARGEST_WRITE;
use crate::{ContentStore, Database, StoreError, Written};

/// It holds the text of every message that is still being written, so there is one for the whole database.
#[derive(Debug)]
pub struct RecordWriter {
    contents: Arc<ContentStore>,
    /// By message ID.
    growing: BTreeMap<String, GrowingText>,
    /// The newest piece of each running call's output that its row does not have yet, by the call's ID.
    growing_tools: BTreeMap<String, Option<String>>,
}

/// One thing that `apply` did, for clients to be told of in this order.
#[derive(Debug, Clone, PartialEq)]
pub enum Applied {
    Written(Written),
    AccountChanged,
    /// New text of a message whose row does not have it yet.
    Streamed(Stream),
}

/// Rows that one write will change, and prompts that it takes out of the queue.
#[derive(Default)]
struct Pending {
    patches: Vec<Patch>,
    prompts_to_drop: Vec<String>,
    tool_spools_to_drop: Vec<PathBuf>,
}

impl RecordWriter {
    pub fn new(contents: Arc<ContentStore>) -> RecordWriter {
        RecordWriter {
            contents,
            growing: BTreeMap::new(),
            growing_tools: BTreeMap::new(),
        }
    }

    /// Carries out the writes in order. `at` is the time in UTC milliseconds.
    /// New text of a message is only held until `save_growing`, or until the message is finished.
    pub fn apply(
        &mut self,
        database: &mut Database,
        writes: Vec<RecordWrite>,
        at: i64,
    ) -> Result<Vec<Applied>, StoreError> {
        let mut pending = Pending::default();
        let mut applied = Vec::new();
        for write in writes {
            match write {
                RecordWrite::Row(patch) => pending.patches.push(patch),
                RecordWrite::TakePrompt { prompt_id, message } => {
                    let message = self.prompt_message(database, &prompt_id, message, at)?;
                    pending.patches.push(message);
                    pending.prompts_to_drop.push(prompt_id);
                }
                RecordWrite::DropPrompt { prompt_id } => pending.prompts_to_drop.push(prompt_id),
                RecordWrite::AppendText { message_id, text } => {
                    // The message's row may be among the writes before this one, and a client needs it first.
                    applied.extend(pending.save(database)?.into_iter().map(Applied::Written));
                    let growing = self.growing.entry(message_id.clone()).or_default();
                    let offset = growing.append(&self.contents, &message_id, &text)?;
                    applied.push(Applied::Streamed(Stream {
                        id: message_id,
                        offset,
                        text,
                    }));
                }
                RecordWrite::FinishMessage { message_id } => {
                    let patch = self.finish_message(database, message_id, at)?;
                    pending.patches.push(patch);
                }
                RecordWrite::ToolInput { id, text } => {
                    let fields = self.preview_and_hash(database, "input", &text, at)?;
                    pending.patches.push(patch(Table::ToolCall, id, fields));
                }
                RecordWrite::AppendToolOutput { id, text } => {
                    self.contents.append_tool_output(&id, &text)?;
                    self.growing_tools
                        .insert(id, Some(preview(&text).to_string()));
                }
                RecordWrite::ToolOutput { id, text, is_final } => {
                    let fields = self.preview_and_hash(database, "output", &text, at)?;
                    if is_final && self.growing_tools.remove(&id).is_some() {
                        pending
                            .tool_spools_to_drop
                            .push(self.contents.tool_spool(&id));
                    }
                    pending.patches.push(patch(Table::ToolCall, id, fields));
                }
                RecordWrite::ToolDiffs { id, diffs } => {
                    let diffs = self.save_diffs(database, diffs, at)?;
                    let fields = Map::from_iter([("diffs".to_string(), json!(diffs))]);
                    pending.patches.push(patch(Table::ToolCall, id, fields));
                }
                RecordWrite::Images { table, id, images } => {
                    // The attachments the row has now are read back, so the writes before this one go first.
                    applied.extend(pending.save(database)?.into_iter().map(Applied::Written));
                    let patch = self.add_images(database, table, id, images, at)?;
                    pending.patches.push(patch);
                }
                RecordWrite::Quota { segment_id, meters } => {
                    database.save_meters(&segment_id, &meters, at)?;
                }
                RecordWrite::Account {
                    segment_id,
                    account,
                } => {
                    if database.save_account(&segment_id, &account, at)? {
                        applied.push(Applied::AccountChanged);
                    }
                }
                RecordWrite::CutShort { chat_id } => {
                    applied.extend(pending.save(database)?.into_iter().map(Applied::Written));
                    pending.patches = self.cut_short_patches(
                        database,
                        Some(&chat_id),
                        at,
                        &mut pending.tool_spools_to_drop,
                    )?;
                }
            }
        }
        applied.extend(pending.save(database)?.into_iter().map(Applied::Written));
        Ok(applied)
    }

    /// Whether a message or a call has text that `save_growing` would save.
    pub fn has_unsaved_text(&self) -> bool {
        self.growing.values().any(|growing| growing.unsaved)
            || self.growing_tools.values().any(Option::is_some)
    }

    /// Saves the newest text of each message that is still being written and of each call that still prints.
    pub fn save_growing(&mut self, database: &mut Database) -> Result<Vec<Written>, StoreError> {
        let mut pending = Pending::default();
        for (id, growing) in &mut self.growing {
            if growing.unsaved {
                growing.unsaved = false;
                let patch = patch(Table::Message, id.clone(), growing.fields());
                pending.patches.push(patch);
            }
        }
        for (id, unsaved) in &mut self.growing_tools {
            if let Some(newest) = unsaved.take() {
                let fields = Map::from_iter([("output_preview".to_string(), json!(newest))]);
                pending
                    .patches
                    .push(patch(Table::ToolCall, id.clone(), fields));
            }
        }
        pending.save(database)
    }

    /// Marks every row that an earlier run of the helper left running as cut short. Run it before any chat starts.
    pub fn cut_short_all(
        &mut self,
        database: &mut Database,
        at: i64,
    ) -> Result<Vec<Written>, StoreError> {
        let mut tool_spools_to_drop = Vec::new();
        let mut patches = self.cut_short_patches(database, None, at, &mut tool_spools_to_drop)?;
        patches.extend(asleep_patches(database)?);
        let mut pending = Pending {
            patches,
            tool_spools_to_drop,
            ..Pending::default()
        };
        let written = pending.save(database)?;
        self.contents.clear_spool()?;
        Ok(written)
    }

    /// The message of a prompt, with the text and the attachments of its row in the queue.
    fn prompt_message(
        &self,
        database: &Database,
        prompt_id: &str,
        mut message: Patch,
        at: i64,
    ) -> Result<Patch, StoreError> {
        let rows = read_rows(
            &database.connection,
            Table::QueuedPrompt,
            "WHERE id = ?1",
            [prompt_id],
        )?;
        let Some(Row::QueuedPrompt(prompt)) = rows.into_iter().next() else {
            return Err(StoreError::PromptMissing(prompt_id.to_string()));
        };
        let text = whole_text_fields(&prompt.text, &self.contents, database, at)?;
        message.fields.extend(text);
        message
            .fields
            .insert("attachments".to_string(), json!(prompt.attachments));
        Ok(message)
    }

    fn finish_message(
        &mut self,
        database: &Database,
        message_id: String,
        at: i64,
    ) -> Result<Patch, StoreError> {
        let fields = match self.growing.remove(&message_id) {
            Some(growing) => growing.finish(&self.contents, database, at)?,
            None => self.finish_from_disk(database, &message_id, at)?,
        };
        Ok(patch(Table::Message, message_id, fields))
    }

    /// Finishes a message whose text this writer does not hold: it has none, or an earlier run of the helper wrote it.
    fn finish_from_disk(
        &self,
        database: &Database,
        message_id: &str,
        at: i64,
    ) -> Result<Map<String, Value>, StoreError> {
        let mut fields = Map::from_iter([("final".to_string(), json!(true))]);
        let spool_file = self.contents.spool_file(message_id);
        if spool_file.exists() {
            let bytes = fs::metadata(&spool_file)
                .map_err(StoreError::io("read the size of", &spool_file))?
                .len();
            let hash = self.contents.adopt(database, &spool_file, at)?;
            fields.insert("content_hash".to_string(), json!(hash));
            fields.insert("text_bytes".to_string(), json!(bytes));
        }
        Ok(fields)
    }

    /// A short text stays whole in the preview. A longer one goes to a content file.
    fn preview_and_hash(
        &self,
        database: &Database,
        name: &str,
        text: &str,
        at: i64,
    ) -> Result<Map<String, Value>, StoreError> {
        let mut hash = None;
        if text.len() > LARGEST_FIELD {
            hash = Some(self.contents.save(database, text.as_bytes(), at)?);
        }
        Ok(Map::from_iter([
            (format!("{name}_preview"), json!(preview(text))),
            (format!("{name}_hash"), json!(hash)),
        ]))
    }

    /// Turns each change into a unified diff in a content file. One that changes nothing is left out.
    fn save_diffs(
        &self,
        database: &Database,
        diffs: Vec<WholeDiff>,
        at: i64,
    ) -> Result<Vec<FileDiff>, StoreError> {
        let mut saved = Vec::new();
        // How many lines the parts before this one have added to each file.
        let mut shifts: HashMap<String, i64> = HashMap::new();
        for WholeDiff {
            path,
            first_line,
            old_text,
            new_text,
        } in diffs
        {
            let shift = shifts.entry(path.clone()).or_default();
            let new = first_line.unwrap_or(1);
            let first = FirstLines {
                old: first_line.map_or(1, |line| line - *shift),
                new,
            };
            let Some(diff) = unified_diff(old_text.as_deref(), new_text.as_deref(), first) else {
                continue;
            };
            let (added, removed) = (line_count(diff.added), line_count(diff.removed));
            *shift += added - removed;
            saved.push(FileDiff {
                path,
                added,
                removed,
                diff_hash: self.contents.save(database, diff.text.as_bytes(), at)?,
            });
        }
        Ok(saved)
    }

    fn add_images(
        &self,
        database: &Database,
        table: Table,
        id: String,
        images: Vec<Image>,
        at: i64,
    ) -> Result<Patch, StoreError> {
        let sql = format!("SELECT attachments FROM {} WHERE id = ?1", table.name());
        let stored: Option<String> = database
            .connection
            .query_row(&sql, [&id], |row| row.get(0))
            .optional()?;
        let mut attachments: Vec<Value> = match stored {
            Some(text) => serde_json::from_str(&text).map_err(StoreError::BadRow)?,
            None => Vec::new(),
        };
        for image in images {
            // An agent can send anything. The trace keeps what is not an image.
            let Ok(bytes) = STANDARD.decode(image.base64) else {
                continue;
            };
            let hash = self.contents.save(database, &bytes, at)?;
            let attachment = match table {
                // A tool call names its images by their hash alone.
                Table::ToolCall => json!(hash),
                _ => json!(Attachment {
                    hash,
                    name: "image".to_string(),
                    mime_type: image_type(&bytes).unwrap_or("image/unknown").to_string(),
                    size: i64::try_from(bytes.len()).unwrap_or(i64::MAX),
                }),
            };
            if !attachments.contains(&attachment) {
                attachments.push(attachment);
            }
        }
        let fields = Map::from_iter([("attachments".to_string(), json!(attachments))]);
        Ok(patch(table, id, fields))
    }

    /// The patches that end each row still running, in one chat or in all of them.
    fn cut_short_patches(
        &mut self,
        database: &Database,
        chat_id: Option<&str>,
        at: i64,
        tool_spools_to_drop: &mut Vec<PathBuf>,
    ) -> Result<Vec<Patch>, StoreError> {
        let running = |sql: &str| -> Result<Vec<String>, StoreError> {
            let ids = database
                .connection
                .prepare_cached(sql)?
                .query_map([chat_id], |row| row.get(0))?
                .collect::<Result<Vec<String>, rusqlite::Error>>()?;
            Ok(ids)
        };
        let ended = [
            (
                Table::ToolCall,
                "SELECT id FROM tool_call WHERE ended_at IS NULL AND (?1 IS NULL OR chat_id = ?1)",
                json!({ "status": "cut_short", "ended_at": at }),
            ),
            (
                Table::Subagent,
                "SELECT id FROM subagent WHERE ended_at IS NULL AND (?1 IS NULL OR chat_id = ?1)",
                json!({ "state": "cut_short", "ended_at": at }),
            ),
            (
                Table::Approval,
                "SELECT id FROM approval WHERE answered_at IS NULL AND (?1 IS NULL OR chat_id = ?1)",
                json!({ "answer": "cancelled", "answered_at": at }),
            ),
            (
                Table::Question,
                "SELECT id FROM question WHERE answered_at IS NULL AND request_id IS NOT NULL
                 AND (?1 IS NULL OR chat_id = ?1)",
                json!({ "answer": "cancelled", "answered_at": at }),
            ),
            (
                Table::Turn,
                "SELECT turn.id FROM turn JOIN segment ON segment.id = turn.segment_id
                 WHERE turn.status = 'running' AND (?1 IS NULL OR segment.chat_id = ?1)",
                json!({ "status": "cut_short", "stalled": false, "ended_at": at }),
            ),
        ];

        let mut patches = Vec::new();
        let messages =
            running("SELECT id FROM message WHERE final = 0 AND (?1 IS NULL OR chat_id = ?1)")?;
        for id in messages {
            patches.push(self.finish_message(database, id, at)?);
        }
        for (table, sql, fields) in ended {
            let Value::Object(fields) = fields else {
                continue;
            };
            for id in running(sql)? {
                let mut fields = fields.clone();
                if table == Table::ToolCall
                    && let Some(bytes) = self.contents.read_live_tool_output(&id)?
                {
                    let text = String::from_utf8_lossy(&bytes);
                    fields.extend(self.preview_and_hash(database, "output", &text, at)?);
                    self.growing_tools.remove(&id);
                    tool_spools_to_drop.push(self.contents.tool_spool(&id));
                }
                patches.push(patch(table, id, fields));
            }
        }
        Ok(patches)
    }
}

/// The patches that make each chat's row say that its agent has stopped. A question that stands still waits.
/// The answer to one is never held.
fn asleep_patches(database: &Database) -> Result<Vec<Patch>, StoreError> {
    let chats = database
        .connection
        .prepare(
            "SELECT id, queue_held_reason, EXISTS (
               SELECT 1 FROM queued_prompt WHERE chat_id = chat.id AND id NOT LIKE '%-answer'
             ) AS has_queue, CASE WHEN EXISTS (
               SELECT 1 FROM question WHERE chat_id = chat.id AND answered_at IS NULL AND request_id IS NULL
             ) THEN 'question' ELSE 'idle' END AS state_asleep
             FROM chat WHERE state != state_asleep OR (has_queue AND NOT queue_held) OR queue_held_reason = 'no_place'",
        )?
        .query_map([], |row| {
            Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?))
        })?
        .collect::<Result<Vec<(String, Option<String>, bool, String)>, rusqlite::Error>>()?;
    let mut patches = Vec::new();
    for (id, reason, has_queue, state) in chats {
        let mut fields = Map::from_iter([("state".to_string(), json!(state))]);
        if has_queue {
            // Nothing gives a place any more to a prompt that waited for one.
            let kept = reason.filter(|reason| reason != "no_place");
            let reason = kept.map_or(json!(HoldReason::AgentStopped), Value::from);
            fields.insert("queue_held".to_string(), json!(true));
            fields.insert("queue_held_reason".to_string(), reason);
        }
        patches.push(patch(Table::Chat, id, fields));
    }
    let handed_over = database
        .connection
        .prepare("SELECT id FROM queued_prompt WHERE goes_in")?
        .query_map([], |row| row.get(0))?
        .collect::<Result<Vec<String>, rusqlite::Error>>()?;
    for id in handed_over {
        let fields = Map::from_iter([("goes_in".to_string(), json!(false))]);
        patches.push(patch(Table::QueuedPrompt, id, fields));
    }
    Ok(patches)
}

impl Pending {
    /// Writes what is pending, in as few writes as the size limit allows.
    fn save(&mut self, database: &mut Database) -> Result<Vec<Written>, StoreError> {
        let patches = std::mem::take(&mut self.patches);
        let prompts_to_drop = std::mem::take(&mut self.prompts_to_drop);
        let mut chunks = patches.chunks(LARGEST_WRITE);
        let mut written = Vec::new();
        if !prompts_to_drop.is_empty() {
            let first = chunks.next().unwrap_or_default();
            written.push(database.write_and_drop(first, &prompts_to_drop)?);
        }
        for chunk in chunks {
            written.push(database.write(chunk)?);
        }
        for file in self.tool_spools_to_drop.drain(..) {
            // The final row is saved. The next start also clears a spool that could not be removed.
            let _ = fs::remove_file(file);
        }
        Ok(written)
    }
}

fn line_count(lines: usize) -> i64 {
    i64::try_from(lines).unwrap_or(i64::MAX)
}

fn patch(table: Table, id: String, fields: Map<String, Value>) -> Patch {
    Patch { table, id, fields }
}

#[cfg(test)]
mod tests {
    use std::time::{Duration, SystemTime};

    use jdesk_core::agent::{AgentCommand, StandardAgent, read_line};
    use jdesk_core::chat::{
        CancelTarget, ChatState, Clocks, Effect, Event, Limits, Phase, StartOptions, SteadyTime,
        WallTime, step,
    };
    use jdesk_core::line::{LinePlace, RawLine, SentRequests};
    use jdesk_core::own_server::ServerFiles;
    use jdesk_core::record::{Agent, ChatStatus, Message, ToolCall, TurnStatus};
    use jdesk_core::recorder::Recorder;
    use proptest::prelude::*;

    use super::*;
    use crate::content::LARGEST_MESSAGE;
    use crate::testing::{chat, folder, message, queued_prompt, segment, tool_call, turn};
    use crate::{DataFolder, Reader, StopSign};

    struct Store {
        _parent: tempfile::TempDir,
        folder: DataFolder,
        database: Database,
        contents: Arc<ContentStore>,
        writer: RecordWriter,
    }

    /// A store with one chat, its segment and the rows given.
    fn store(rows: &[Patch]) -> Store {
        let parent = tempfile::tempdir().unwrap();
        let folder = folder(&parent);
        let mut database = Database::open(&folder).unwrap();
        database
            .write(&[chat("one", 1), segment("s", "one", 1)])
            .unwrap();
        if !rows.is_empty() {
            database.write(rows).unwrap();
        }
        let contents = Arc::new(ContentStore::new(&folder));
        let writer = RecordWriter::new(Arc::clone(&contents));
        Store {
            _parent: parent,
            folder,
            database,
            contents,
            writer,
        }
    }

    impl Store {
        fn apply(&mut self, writes: Vec<RecordWrite>) {
            self.writer.apply(&mut self.database, writes, 9).unwrap();
        }

        fn rows(&self, table: Table) -> Vec<Row> {
            read_rows(&self.database.connection, table, "ORDER BY rowid", []).unwrap()
        }

        fn message(&self) -> Message {
            match self.rows(Table::Message).as_slice() {
                [Row::Message(message)] => message.clone(),
                other => panic!("not one message: {other:?}"),
            }
        }

        fn tool_call(&self) -> ToolCall {
            match self.rows(Table::ToolCall).as_slice() {
                [Row::ToolCall(tool_call)] => tool_call.clone(),
                other => panic!("not one tool call: {other:?}"),
            }
        }

        fn append(&mut self, text: &str) {
            self.apply(vec![RecordWrite::AppendText {
                message_id: "m".to_string(),
                text: text.to_string(),
            }]);
        }

        fn finish(&mut self) {
            self.apply(vec![RecordWrite::FinishMessage {
                message_id: "m".to_string(),
            }]);
        }

        fn spool_is_empty(&self) -> bool {
            fs::read_dir(self.folder.spool()).unwrap().next().is_none()
        }
    }

    fn with_message() -> Store {
        store(&[turn("t", "s", 1), message("m", "one", "t", 1)])
    }

    #[test]
    fn a_field_goes_to_a_file_only_over_its_limit() {
        let mut store = store(&[turn("t", "s", 1), tool_call("c", "one", "t", 1)]);
        let fits = "a".repeat(LARGEST_FIELD);
        // The limit falls inside the last character.
        let too_long = format!("{}é", "b".repeat(LARGEST_FIELD - 1));
        store.apply(vec![
            RecordWrite::ToolInput {
                id: "c".to_string(),
                text: fits.clone(),
            },
            RecordWrite::ToolOutput {
                id: "c".to_string(),
                is_final: true,
                text: too_long.clone(),
            },
        ]);

        let row = store.tool_call();
        assert_eq!(row.input_preview, Some(fits));
        assert_eq!(row.input_hash, None);
        assert_eq!(row.output_preview, Some("b".repeat(LARGEST_FIELD - 1)));
        let whole = store.contents.read(&row.output_hash.unwrap()).unwrap();
        assert_eq!(whole, too_long.as_bytes());

        store.apply(vec![RecordWrite::ToolOutput {
            id: "c".to_string(),
            is_final: true,
            text: "short again".to_string(),
        }]);
        assert_eq!(store.tool_call().output_hash, None);
    }

    #[test]
    fn a_message_stays_in_its_row_up_to_the_limit() {
        let mut store = with_message();
        let half = "a".repeat(LARGEST_MESSAGE / 2);
        store.append(&half);
        store.append(&half);
        store.writer.save_growing(&mut store.database).unwrap();
        let row = store.message();
        assert_eq!(row.text.len(), LARGEST_MESSAGE);
        assert_eq!((row.text_bytes, row.r#final), (None, false));
        assert!(store.spool_is_empty());
        let nothing_new = store.writer.save_growing(&mut store.database).unwrap();
        assert_eq!(nothing_new, []);

        store.finish();
        let row = store.message();
        assert_eq!(row.text.len(), LARGEST_MESSAGE);
        assert_eq!((row.content_hash, row.r#final), (None, true));
    }

    #[test]
    fn a_new_message_is_announced_before_its_text_and_offsets_count_as_javascript_does() {
        let mut store = store(&[turn("t", "s", 1)]);
        let append = |text: &str| RecordWrite::AppendText {
            message_id: "m".to_string(),
            text: text.to_string(),
        };
        let writes = vec![
            RecordWrite::Row(message("m", "one", "t", 1)),
            append("é😀"),
            append("!"),
        ];
        let applied = store.writer.apply(&mut store.database, writes, 9).unwrap();
        let streamed = |offset: usize, text: &str| {
            Applied::Streamed(Stream {
                id: "m".to_string(),
                offset,
                text: text.to_string(),
            })
        };
        assert!(matches!(applied[0], Applied::Written(_)));
        assert_eq!(applied[1..], [streamed(0, "é😀"), streamed(3, "!")]);
    }

    #[test]
    fn a_longer_message_grows_in_a_spool_file_that_becomes_content() {
        let mut store = with_message();
        let start = "é".repeat(LARGEST_MESSAGE / 2);
        store.append(&start);
        store.append("x");
        store.append("the end");
        store.writer.save_growing(&mut store.database).unwrap();
        let row = store.message();
        assert_eq!(row.text, "é".repeat(LARGEST_FIELD / 2));
        assert_eq!(row.text_bytes, Some(LARGEST_MESSAGE as i64 + 8));
        assert_eq!((row.content_hash, row.r#final), (None, false));
        // A sweep leaves a text that is still being written.
        let later = SystemTime::now() + Duration::from_secs(9999);
        store
            .contents
            .sweep(&mut store.database, later, &StopSign::default())
            .unwrap();

        store.finish();
        let row = store.message();
        assert!(row.r#final);
        assert_eq!(row.text_bytes, Some(LARGEST_MESSAGE as i64 + 8));
        let whole = store.contents.read(&row.content_hash.unwrap()).unwrap();
        assert_eq!(whole, format!("{start}xthe end").as_bytes());
        assert!(store.spool_is_empty());
    }

    #[test]
    fn a_long_message_that_a_crash_cut_off_is_kept() {
        let mut store = with_message();
        let start = "a".repeat(LARGEST_MESSAGE + 1);
        store.append(&start);
        store.writer.save_growing(&mut store.database).unwrap();
        store.append(" and more");
        fs::write(store.folder.spool().join("old.partial"), "half").unwrap();

        store.writer = RecordWriter::new(Arc::clone(&store.contents));
        store.writer.cut_short_all(&mut store.database, 9).unwrap();
        let row = store.message();
        assert!(row.r#final);
        assert_eq!(row.text.len(), LARGEST_FIELD);
        assert_eq!(row.text_bytes, Some(LARGEST_MESSAGE as i64 + 10));
        let whole = store.contents.read(&row.content_hash.unwrap()).unwrap();
        assert_eq!(whole, format!("{start} and more").as_bytes());
        assert!(store.spool_is_empty());
    }

    #[test]
    fn cutting_one_chat_short_leaves_the_others() {
        let mut store = store(&[
            turn("t", "s", 1),
            patch(
                Table::Turn,
                "t".to_string(),
                Map::from_iter([("stalled".to_string(), json!(true))]),
            ),
            tool_call("c", "one", "t", 1),
            chat("two", 1),
            segment("s2", "two", 1),
            turn("t2", "s2", 1),
        ]);
        store.apply(vec![RecordWrite::CutShort {
            chat_id: "one".to_string(),
        }]);
        let turns: Vec<(TurnStatus, bool)> = store
            .rows(Table::Turn)
            .iter()
            .map(|row| match row {
                Row::Turn(turn) => (turn.status, turn.stalled),
                other => panic!("not a turn: {other:?}"),
            })
            .collect();
        assert_eq!(
            turns,
            [(TurnStatus::CutShort, false), (TurnStatus::Running, false)]
        );
        assert_eq!(store.tool_call().ended_at, Some(9));
    }

    #[test]
    fn a_new_run_of_the_helper_finds_every_chat_idle_with_its_prompts_held() {
        let mut store = store(&[
            queued_prompt("p", "one", 1),
            chat("two", 1),
            chat("three", 1),
        ]);
        for id in ["one", "two"] {
            let fields = Map::from_iter([("state".to_string(), json!("working"))]);
            let row = patch(Table::Chat, id.to_string(), fields);
            store.database.write(&[row]).unwrap();
        }
        let written = store.writer.cut_short_all(&mut store.database, 9).unwrap();
        // The third chat's row was right already.
        assert_eq!(written[0].rows.len(), 2);
        let chats: Vec<(ChatStatus, Option<HoldReason>)> = store
            .rows(Table::Chat)
            .iter()
            .map(|row| match row {
                Row::Chat(chat) => (chat.state, chat.queue_held_reason),
                other => panic!("not a chat: {other:?}"),
            })
            .collect();
        let held = Some(HoldReason::AgentStopped);
        assert_eq!(
            chats,
            [
                (ChatStatus::Idle, held),
                (ChatStatus::Idle, None),
                (ChatStatus::Idle, None)
            ]
        );
    }

    #[test]
    fn a_prompt_that_is_sent_leaves_the_queue_and_becomes_a_message() {
        let mut store = store(&[queued_prompt("p", "one", 1)]);
        let take = || {
            let fields = json!({ "chat_id": "one", "turn_id": "p", "position": 1, "role": "user", "final": true });
            let Value::Object(fields) = fields else {
                unreachable!();
            };
            vec![
                RecordWrite::Row(turn("p", "s", 1)),
                RecordWrite::TakePrompt {
                    prompt_id: "p".to_string(),
                    message: patch(Table::Message, "p-message".to_string(), fields),
                },
            ]
        };
        store.apply(take());
        assert_eq!(store.message().text, "Sort the list.");
        assert_eq!(store.rows(Table::QueuedPrompt), []);

        let again = store.writer.apply(&mut store.database, take(), 9);
        assert!(matches!(again, Err(StoreError::PromptMissing(_))));
    }

    #[test]
    fn what_a_call_prints_is_saved_with_the_growing_text_and_not_with_each_piece() {
        let mut store = store(&[turn("t", "s", 1), tool_call("c", "one", "t", 1)]);
        let print = |text: &str| RecordWrite::AppendToolOutput {
            id: "c".to_string(),
            text: text.to_string(),
        };
        store.apply(vec![print("fern\n")]);
        store.apply(vec![print("moss\n")]);
        assert_eq!(store.tool_call().output_preview, None);
        assert!(store.writer.has_unsaved_text());

        let written = store.writer.save_growing(&mut store.database).unwrap();
        assert_eq!(written.len(), 1);
        assert_eq!(store.tool_call().output_preview.as_deref(), Some("moss\n"));
        assert!(!store.writer.has_unsaved_text());
        let live = store.contents.read_live_tool_output("c").unwrap();
        assert_eq!(live.as_deref(), Some(&b"fern\nmoss\n"[..]));

        store.apply(vec![print("reed\n")]);
        store.apply(vec![RecordWrite::ToolOutput {
            id: "c".to_string(),
            text: "fern\nmoss\nreed\n".to_string(),
            is_final: true,
        }]);
        assert!(!store.writer.has_unsaved_text());
        assert_eq!(
            store.tool_call().output_preview.as_deref(),
            Some("fern\nmoss\nreed\n")
        );
        assert!(store.spool_is_empty());
    }

    #[test]
    fn the_parts_of_a_change_have_the_numbers_of_both_files() {
        let mut store = store(&[turn("t", "s", 1), tool_call("c", "one", "t", 1)]);
        let part = |path: &str, first_line: Option<i64>, old: &str, new: &str| WholeDiff {
            path: path.to_string(),
            first_line,
            old_text: Some(old.to_string()),
            new_text: Some(new.to_string()),
        };
        store.apply(vec![RecordWrite::ToolDiffs {
            id: "c".to_string(),
            diffs: vec![
                part("/work/a", Some(4), "x", "x\ny\nz"),
                part("/work/b", None, "", ""),
                part("/work/a", Some(90), "one", "two"),
                part("/work/b", Some(7), "one", "two"),
            ],
        }]);
        let headers: Vec<(String, String)> = store
            .tool_call()
            .diffs
            .iter()
            .map(|diff| {
                let text =
                    String::from_utf8(store.contents.read(&diff.diff_hash).unwrap()).unwrap();
                (diff.path.clone(), text.lines().next().unwrap().to_string())
            })
            .collect();
        let header = |path: &str, header: &str| (path.to_string(), header.to_string());
        assert_eq!(
            headers,
            [
                header("/work/a", "@@ -4,1 +4,3 @@"),
                header("/work/a", "@@ -88,1 +90,1 @@"),
                header("/work/b", "@@ -7,1 +7,1 @@"),
            ]
        );
    }

    #[test]
    fn images_add_up_in_the_order_they_came() {
        let mut store = with_message();
        let images = |all: &[&str]| RecordWrite::Images {
            table: Table::Message,
            id: "m".to_string(),
            images: all
                .iter()
                .map(|base64| Image {
                    base64: base64.to_string(),
                })
                .collect(),
        };
        store.apply(vec![images(&["AAEC"])]);
        store.apply(vec![images(&["AAEC", "not base64", "/w=="])]);
        let attachments = store.message().attachments;
        assert_eq!(attachments.len(), 2);
        let bytes = |index: usize| store.contents.read(&attachments[index].hash).unwrap();
        assert_eq!((bytes(0), bytes(1)), (vec![0, 1, 2], vec![255]));
        assert_eq!(attachments[0].size, 3);
    }

    // From an agent's lines to rows

    /// One chat with everything that carries an agent's lines to its rows, and no agent.
    struct Run {
        store: Store,
        agent: StandardAgent,
        state: ChatState,
        recorder: Recorder,
        sent: SentRequests,
        now: Clocks,
        line: i64,
        next_queue_position: i64,
    }

    impl Run {
        fn new() -> Run {
            let store = store(&[]);
            let mut reader = Reader::open(&store.folder).unwrap();
            let resume = reader.resume_point("one").unwrap().unwrap();
            Run {
                store,
                agent: StandardAgent {
                    kind: Agent::Claude,
                    command: AgentCommand {
                        program: "/bin/made-up".to_string(),
                        arguments: Vec::new(),
                        environment: BTreeMap::new(),
                    },
                    sign_in_command: "made-up login",
                    trust_files: Vec::new(),
                    server_files: ServerFiles {
                        in_home: ".made-up.json",
                        in_folder: ".made-up/servers.json",
                    },
                },
                state: ChatState::asleep(Vec::new(), HoldReason::AgentStopped),
                recorder: Recorder::new("one".to_string(), "s".to_string(), resume.next),
                sent: SentRequests::default(),
                now: Clocks {
                    steady: SteadyTime(0),
                    wall: WallTime(1_800_000_000_000),
                },
                line: 0,
                next_queue_position: 1,
            }
        }

        fn take(&mut self, event: Event) {
            let limits = Limits {
                stall: Duration::from_secs(300),
                long_running: Duration::from_secs(900),
                agent_marks_late_turn_end: false,
                allows_own_wait: false,
                takes_messages: false,
                keeps_messages_for_requests: false,
            };
            let Ok(step) = step(&self.state, event, self.now, &limits) else {
                return;
            };
            self.state = step.state;
            for effect in step.effects {
                match effect {
                    Effect::Write(write) => {
                        let writes = self.recorder.record(&write);
                        self.store
                            .writer
                            .apply(&mut self.store.database, writes, write.at)
                            .unwrap();
                    }
                    Effect::SendPrompt { turn_id, .. } => {
                        let request = json!({ "id": turn_id, "method": "session/prompt" });
                        self.sent.note_sent(&request.to_string());
                    }
                    _ => {}
                }
            }
        }

        fn hear(&mut self, message: &Value) {
            let place = LinePlace {
                segment_id: "s".to_string(),
                number: self.line,
            };
            self.line += 1;
            let line = RawLine::new(place, &message.to_string());
            for event in read_line(&self.agent, &line, &mut self.sent, self.state.process) {
                self.take(event);
            }
        }

        fn hear_update(&mut self, update: Value) {
            self.hear(&json!({
                "method": "session/update",
                "params": { "sessionId": "main", "update": update },
            }));
        }

        fn start(&mut self) {
            self.take(Event::StartAsked(StartOptions {
                mode: "default".to_string(),
                model: None,
                effort: None,
                is_shared: false,
            }));
            let process = self.state.process;
            self.take(Event::AgentReady { process });
        }

        fn submit(&mut self, prompt_id: &str) {
            let prompt = queued_prompt(prompt_id, "one", self.next_queue_position);
            self.next_queue_position += 1;
            self.store.database.write(&[prompt]).unwrap();
            self.take(Event::PromptSubmitted {
                prompt_id: prompt_id.to_string(),
                into_turn: false,
            });
        }
    }

    #[test]
    fn a_turn_with_an_approval_ends_up_in_its_rows() {
        let mut run = Run::new();
        run.start();
        run.submit("p");
        run.hear_update(json!({
            "sessionUpdate": "agent_message_chunk",
            "content": { "type": "text", "text": "I will " },
        }));
        run.hear_update(json!({
            "sessionUpdate": "agent_message_chunk",
            "content": { "type": "text", "text": "write it." },
        }));
        run.hear_update(json!({
            "sessionUpdate": "tool_call",
            "toolCallId": "t-1",
            "title": "Write list.txt",
            "kind": "edit",
            "content": [{ "type": "diff", "path": "/work/list.txt", "newText": "one\n" }],
        }));
        run.hear(&json!({
            "id": 3,
            "method": "session/request_permission",
            "params": {
                "sessionId": "main",
                "toolCall": { "toolCallId": "t-1" },
                "options": [{ "optionId": "yes" }],
            },
        }));
        let row_id = run.state.open_requests.keys().next().unwrap().clone();
        run.take(Event::RequestAnswered {
            row_id,
            answer: jdesk_core::change::Answer::Chosen {
                option_id: "yes".to_string(),
            },
        });
        run.hear_update(json!({
            "sessionUpdate": "tool_call_update",
            "toolCallId": "t-1",
            "status": "completed",
        }));
        run.hear(&json!({
            "id": "p",
            "result": { "stopReason": "end_turn", "usage": { "totalTokens": 7 } },
        }));

        let mut reader = Reader::open(&run.store.folder).unwrap();
        let page = reader.history("one", None, 10).unwrap().unwrap();
        let [
            Row::Approval(approval),
            Row::ToolCall(tool_call),
            Row::Message(reply),
            Row::Message(prompt),
            Row::Segment(_),
            Row::Turn(turn),
            Row::Usage(usage),
        ] = page.rows.as_slice()
        else {
            panic!("other rows: {:?}", page.rows);
        };
        assert_eq!(
            (prompt.text.as_str(), prompt.position),
            ("Sort the list.", 1)
        );
        assert_eq!(
            (reply.text.as_str(), reply.r#final),
            ("I will write it.", true)
        );
        assert_eq!(tool_call.status, "completed");
        assert!(tool_call.ended_at.is_some());
        let diff = &tool_call.diffs[0];
        assert_eq!((diff.added, diff.removed), (1, 0));
        let text = run.store.contents.read(&diff.diff_hash).unwrap();
        assert_eq!(text, b"@@ -0,0 +1,1 @@\n+one\n");
        assert_eq!(approval.tool_call_id.as_ref(), Some(&tool_call.id));
        assert_eq!(approval.answer, Some(json!("yes")));
        assert_eq!(turn.status, TurnStatus::Ended);
        assert_eq!(usage.tokens, Some(json!({ "total": { "totalTokens": 7 } })));
    }

    #[derive(Debug, Clone)]
    enum Action {
        Start,
        Submit,
        Hear(Value),
        EndPrompt(bool),
        Answer,
        Cancel,
        Sleep,
        Release,
        Remove,
        Exit,
        Wait(i64),
        SaveGrowing,
    }

    fn any_update() -> impl Strategy<Value = Value> {
        let text = prop_oneof![
            3 => Just("word ".to_string()),
            1 => Just("x".repeat(LARGEST_MESSAGE / 2 + 1)),
        ];
        let status = prop_oneof![
            Just(json!(null)),
            Just(json!("in_progress")),
            Just(json!("completed")),
            Just(json!("made_up"))
        ];
        prop_oneof![
            4 => (text, prop_oneof![Just("agent_message_chunk"), Just("agent_thought_chunk")])
                .prop_map(|(text, kind)| json!({ "sessionUpdate": kind, "content": { "type": "text", "text": text } })),
            1 => Just(json!({ "sessionUpdate": "agent_message_chunk", "content": { "type": "image", "data": "AAEC" } })),
            4 => (0..3, any::<bool>(), status).prop_map(|(id, starts, status)| json!({
                "sessionUpdate": if starts { "tool_call" } else { "tool_call_update" },
                "toolCallId": format!("t-{id}"),
                "status": status,
                "rawOutput": "o".repeat(5000),
            })),
            1 => Just(json!({ "sessionUpdate": "subagent_update", "sessionId": "child", "state": { "state": "running" } })),
            1 => Just(json!({ "sessionUpdate": "usage_update", "used": 5, "size": 9 })),
            1 => Just(json!({ "sessionUpdate": "plan", "entries": [] })),
            1 => Just(json!({ "sessionUpdate": "session_info_update", "title": null })),
            1 => Just(json!({ "sessionUpdate": "made_up", "content": 1 })),
        ]
    }

    fn any_action() -> impl Strategy<Value = Action> {
        let session = prop_oneof![3 => Just("main"), 1 => Just("child")];
        let request = prop_oneof![
            Just(
                json!({ "id": 1, "method": "session/request_permission", "params": { "toolCall": { "toolCallId": "t-8" } } })
            ),
            Just(
                json!({ "id": 2, "method": "elicitation/create", "params": { "toolCallId": "t-9" } })
            ),
        ];
        prop_oneof![
            2 => Just(Action::Start),
            3 => Just(Action::Submit),
            12 => (session, any_update()).prop_map(|(session, update)| Action::Hear(
                json!({ "method": "session/update", "params": { "sessionId": session, "update": update } })
            )),
            2 => request.prop_map(Action::Hear),
            3 => any::<bool>().prop_map(Action::EndPrompt),
            1 => Just(Action::Answer),
            1 => Just(Action::Cancel),
            1 => Just(Action::Sleep),
            1 => Just(Action::Release),
            1 => Just(Action::Remove),
            1 => Just(Action::Exit),
            2 => (0i64..1000).prop_map(Action::Wait),
            1 => Just(Action::SaveGrowing),
        ]
    }

    proptest! {
        #![proptest_config(ProptestConfig::with_cases(48))]

        /// `Run::take` panics when the store refuses a write.
        #[test]
        fn the_store_takes_every_write_and_a_sleeping_chat_has_nothing_running(
            actions in proptest::collection::vec(any_action(), 0..40),
        ) {
            let mut run = Run::new();
            run.start();
            for (index, action) in actions.into_iter().enumerate() {
                let process = run.state.process;
                match action {
                    Action::Start => run.start(),
                    Action::Submit => run.submit(&format!("p-{index}")),
                    Action::Hear(message) => run.hear(&message),
                    Action::EndPrompt(well) => {
                        if let Some(turn) = &run.state.turn {
                            let reason = if well { "end_turn" } else { "refusal" };
                            let id = turn.id.clone();
                            run.hear(&json!({ "id": id, "result": { "stopReason": reason, "usage": {} } }));
                        }
                    }
                    Action::Answer => {
                        let row_id = run.state.open_requests.keys().next().cloned().unwrap_or_default();
                        run.take(Event::RequestAnswered { row_id, answer: jdesk_core::change::Answer::Cancelled });
                    }
                    Action::Cancel => {
                        let target = match &run.state.turn {
                            Some(turn) => CancelTarget::Turn(turn.id.clone()),
                            None => CancelTarget::BackgroundWork,
                        };
                        run.take(Event::CancelAsked(target));
                    }
                    Action::Sleep => run.take(Event::SleepAsked),
                    Action::Release => run.take(Event::QueueReleased),
                    Action::Remove => {
                        let prompt_id = run.state.queue.last().cloned().unwrap_or_default();
                        run.take(Event::PromptRemoved { prompt_id });
                    }
                    Action::Exit => run.take(Event::AgentExited { process, code: None }),
                    Action::Wait(seconds) => {
                        run.now.steady.0 += seconds * 1000;
                        run.now.wall.0 += seconds * 1000;
                        run.take(Event::Tick);
                    }
                    Action::SaveGrowing => {
                        run.store.writer.save_growing(&mut run.store.database).unwrap();
                    }
                }
                if run.state.phase == Phase::Asleep {
                    let left = run.store.writer.cut_short_patches(&run.store.database, Some("one"), 0, &mut Vec::new()).unwrap();
                    prop_assert_eq!(left, []);
                    prop_assert!(run.store.writer.growing.is_empty());
                    prop_assert!(run.store.spool_is_empty());
                }
            }

            let mut reader = Reader::open(&run.store.folder).unwrap();
            let resume = reader.resume_point("one").unwrap().unwrap();
            let line_after_rows = reader.line_after_rows(&resume.segment.id).unwrap();
            let waiting: Vec<String> = resume.queue.into_iter().map(|prompt| prompt.id).collect();
            prop_assert_eq!(waiting, run.state.queue);
            prop_assert!(line_after_rows <= run.line);
        }
    }
}
