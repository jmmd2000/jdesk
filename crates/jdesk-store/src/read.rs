//! Reads of the record, on a connection that can't write.

use std::collections::BTreeSet;
use std::time::Duration;

use jdesk_core::api::{ChangesSinceReply, ChatHistoryReply, ChatRowsReply, ChatsListReply};
use jdesk_core::handover::{Past, Said};
use jdesk_core::mcp_use::{CallInTurn, StoredCall};
use jdesk_core::record::{Agent, Chat, Layout, QueuedPrompt, Role, Row, Segment, Table, ToolCall};
use jdesk_core::recorder::NextPositions;
use jdesk_core::summary::Entry;
use rusqlite::{Connection, OpenFlags, OptionalExtension};
use serde_json::Value;

use crate::database::meta_time;
use crate::delete::deleted_between;
use crate::tables::{TABLES, THREAD_TABLES, read_rows};
use crate::write::change_number;
use crate::{DataFolder, MetaKey, StoreError};

/// How much room one table or index takes in the database file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TableSize {
    pub name: String,
    pub bytes: u64,
}

/// Where a chat's record left off.
#[derive(Debug, Clone, PartialEq)]
pub struct ResumePoint {
    pub chat: Chat,
    /// The chat's newest segment.
    pub segment: Segment,
    pub next: NextPositions,
    /// The prompts that wait to be sent, in order.
    pub queue: Vec<QueuedPrompt>,
    pub next_queue_position: i64,
    /// The IDs of the questions that stand until they are answered.
    pub standing_questions: Vec<String>,
}

/// What a summary of a chat is made from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SummaryInput {
    pub project_id: Option<String>,
    /// The newest turn that has ended.
    pub last_turn_id: Option<String>,
    /// What was said and done, oldest first.
    pub entries: Vec<Entry>,
}

/// Where a page of a list ended: what its last row is ordered by.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ListPlace {
    pub change: i64,
    /// The time that comes after the change number in the order. Zero for a list whose order has none.
    pub at: i64,
    pub id: String,
}

impl ListPlace {
    /// Reads what `to_cursor` gave. `None` for any other text.
    pub fn from_cursor(cursor: &str) -> Option<ListPlace> {
        let (change, rest) = cursor.split_once(' ')?;
        let (at, id) = rest.split_once(' ')?;
        Some(ListPlace {
            change: change.parse().ok()?,
            at: at.parse().ok()?,
            id: id.to_string(),
        })
    }

    /// Before every row of any list.
    pub(crate) fn newest() -> ListPlace {
        ListPlace {
            change: i64::MAX,
            at: i64::MAX,
            id: String::new(),
        }
    }

    pub(crate) fn to_cursor(&self) -> String {
        format!("{} {} {}", self.change, self.at, self.id)
    }
}

/// What an answer to an approval or a question is checked against.
#[derive(Debug, Clone, PartialEq)]
pub struct OpenRequest {
    pub chat_id: String,
    pub answered_at: Option<i64>,
    pub options: Value,
    /// The text of a question that has no request to reply to.
    pub standing_message: Option<String>,
}

/// What the session of a segment offered. A column that holds nothing is null.
#[derive(Debug, Clone, PartialEq)]
pub struct StoredOffer {
    pub segment_id: String,
    pub agent: Agent,
    pub commands: Value,
    pub options: Value,
}

/// A read-only connection to the database.
///
/// Each read of rows sees one snapshot and gives its change number. A page's `limit` is at least 1.
pub struct Reader {
    pub(crate) connection: Connection,
    pub(crate) folder: DataFolder,
    /// Whether the index of the search is attached. It is when it is first needed.
    pub(crate) has_search: bool,
}

impl Reader {
    /// Opens a database that `Database::open` has already brought up to date.
    pub fn open(folder: &DataFolder) -> Result<Reader, StoreError> {
        let flags = OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX;
        let connection = Connection::open_with_flags(folder.database_file(), flags)?;
        connection.busy_timeout(Duration::from_secs(5))?;
        Ok(Reader {
            connection,
            folder: folder.clone(),
            has_search: false,
        })
    }

    /// Fails when the database can't answer the smallest question.
    pub fn ping(&self) -> Result<(), StoreError> {
        self.connection.query_row("SELECT 1", [], |_| Ok(()))?;
        Ok(())
    }

    /// The number of the last write.
    pub fn change(&self) -> Result<i64, StoreError> {
        change_number(&self.connection)
    }

    /// Reads a time the helper stored, in UTC milliseconds.
    pub fn meta_time(&self, key: MetaKey) -> Result<Option<i64>, StoreError> {
        meta_time(&self.connection, key)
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

    /// A page of the chats, archived ones included, the latest activity first, starting after `after`.
    /// Those that work in `hidden_folder`, or in a folder inside it, are left out. The first page also has every project, and
    /// the sessions from outside jdesk that are not hidden.
    pub fn chats(
        &mut self,
        after: Option<&ListPlace>,
        limit: u32,
        hidden_folder: Option<&str>,
    ) -> Result<ChatsListReply, StoreError> {
        let snapshot = self.connection.transaction()?;
        let newest = ListPlace::newest();
        let mut beside = Vec::new();
        if after.is_none() {
            beside.extend(read_rows(
                &snapshot,
                Table::Project,
                "ORDER BY name, id",
                [],
            )?);
            beside.extend(read_rows(
                &snapshot,
                Table::OutsideSession,
                "WHERE NOT hidden AND (?1 IS NULL OR substr(folder || '/', 1, length(?1) + 1) != ?1 || '/')
                 ORDER BY updated_at DESC, id",
                [hidden_folder],
            )?);
        }
        let after = after.unwrap_or(&newest);
        // One more than the page holds, to see whether another page follows.
        let mut chats: Vec<Chat> = read_rows(
            &snapshot,
            Table::Chat,
            "WHERE origin != 'prepared' AND (activity_change, last_activity_at, id) < (?1, ?5, ?2)
             AND (?4 IS NULL OR substr(folder || '/', 1, length(?4) + 1) != ?4 || '/')
             ORDER BY activity_change DESC, last_activity_at DESC, id DESC LIMIT ?3",
            (after.change, &after.id, limit + 1, hidden_folder, after.at),
        )?
        .into_iter()
        .filter_map(|row| match row {
            Row::Chat(chat) => Some(chat),
            _ => None,
        })
        .collect();

        let more = chats.len() > limit as usize;
        chats.truncate(limit as usize);
        let next = chats.last().filter(|_| more).map(|chat| {
            let place = ListPlace {
                change: chat.activity_change,
                at: chat.last_activity_at,
                id: chat.id.clone(),
            };
            place.to_cursor()
        });
        let mut related = Vec::new();
        for chat in &chats {
            related.extend(state_of_chat(&snapshot, &chat.id)?);
        }
        Ok(ChatsListReply {
            change: change_number(&snapshot)?,
            rows: chats
                .into_iter()
                .map(Row::Chat)
                .chain(beside)
                .chain(related)
                .collect(),
            next,
        })
    }

    /// A page of one chat's thread below the position `before`, newest first. The newest page also has what the chat's state
    /// is read from, as the chat list does. `None` when there is no such chat.
    pub fn history(
        &mut self,
        chat_id: &str,
        before: Option<i64>,
        limit: u32,
    ) -> Result<Option<ChatHistoryReply>, StoreError> {
        let snapshot = self.connection.transaction()?;
        if read_rows(&snapshot, Table::Chat, "WHERE id = ?1", [chat_id])?.is_empty() {
            return Ok(None);
        }

        let state = match before {
            None => state_of_chat(&snapshot, chat_id)?,
            Some(_) => Vec::new(),
        };
        let before = before.unwrap_or(i64::MAX);
        // Rows that share a position stay on one page, so the page is cut at a position and not at a row.
        let positions = union_of(&THREAD_TABLES, |table| {
            format!("SELECT position FROM {table} WHERE chat_id = ?1 AND position < ?2")
        });
        let lowest: Option<i64> = snapshot
            .prepare_cached(&format!(
                "{positions} ORDER BY position DESC LIMIT 1 OFFSET ?3"
            ))?
            .query_row((chat_id, before, limit - 1), |row| row.get(0))
            .optional()?;
        let from = lowest.unwrap_or(i64::MIN);

        let mut rows = Vec::new();
        for table in THREAD_TABLES {
            rows.extend(read_rows(
                &snapshot,
                table,
                "WHERE chat_id = ?1 AND position >= ?2 AND position < ?3",
                (chat_id, from, before),
            )?);
        }
        rows.sort_by_key(|row| std::cmp::Reverse(row.thread_position()));

        let next = match lowest {
            Some(lowest) => snapshot
                .prepare_cached(&format!("{positions} LIMIT 1"))?
                .exists((chat_id, lowest))?
                .then_some(lowest),
            None => None,
        };
        rows.extend(turns_of_rows(&snapshot, &rows)?);
        for row in state {
            if !rows.contains(&row) {
                rows.push(row);
            }
        }
        Ok(Some(ChatHistoryReply {
            change: change_number(&snapshot)?,
            rows,
            before: next,
        }))
    }

    pub fn tool_call(&self, id: &str) -> Result<Option<ToolCall>, StoreError> {
        let rows = read_rows(&self.connection, Table::ToolCall, "WHERE id = ?1", [id])?;
        Ok(rows.into_iter().find_map(|row| match row {
            Row::ToolCall(call) => Some(call),
            _ => None,
        }))
    }

    /// Every tool call of a chat that changed a file, with the chat's segments and the calls' turns. A call that failed or
    /// was refused changed nothing. `None` when there is no such chat.
    pub fn chat_changes(&mut self, chat_id: &str) -> Result<Option<ChatRowsReply>, StoreError> {
        let snapshot = self.connection.transaction()?;
        if read_rows(&snapshot, Table::Chat, "WHERE id = ?1", [chat_id])?.is_empty() {
            return Ok(None);
        }
        const CHANGED: &str = "chat_id = ?1 AND status = 'completed' AND diffs != '[]'";
        let mut rows = read_rows(
            &snapshot,
            Table::Segment,
            "WHERE chat_id = ?1 ORDER BY position",
            [chat_id],
        )?;
        rows.extend(read_rows(
            &snapshot,
            Table::Turn,
            &format!("WHERE id IN (SELECT turn_id FROM tool_call WHERE {CHANGED})"),
            [chat_id],
        )?);
        rows.extend(read_rows(
            &snapshot,
            Table::ToolCall,
            &format!("WHERE {CHANGED} ORDER BY position"),
            [chat_id],
        )?);
        Ok(Some(ChatRowsReply {
            change: change_number(&snapshot)?,
            rows,
        }))
    }

    /// What a summary of the chat is made from. `None` when there is no such chat.
    /// What a subagent said and did is left out, and so are the turns that wrote a summary.
    pub fn summary_input(&mut self, chat_id: &str) -> Result<Option<SummaryInput>, StoreError> {
        let snapshot = self.connection.transaction()?;
        let project_id = snapshot
            .query_row(
                "SELECT project_id FROM chat WHERE id = ?1",
                [chat_id],
                |row| row.get(0),
            )
            .optional()?;
        let Some(project_id) = project_id else {
            return Ok(None);
        };
        let mut statement = snapshot.prepare_cached(
            "WITH read_turn AS (
               SELECT turn.id FROM turn JOIN segment ON segment.id = turn.segment_id
               WHERE segment.chat_id = ?1 AND turn.kind != 'summary' AND NOT segment.hidden
             )
             SELECT position, role AS kind, text FROM message
             WHERE turn_id IN read_turn AND role IN ('user', 'agent') AND subagent_id IS NULL
             UNION ALL
             SELECT position, status, title FROM tool_call
             WHERE turn_id IN read_turn AND subagent_id IS NULL
             ORDER BY position",
        )?;
        let mut rows = statement.query([chat_id])?;
        let mut entries = Vec::new();
        while let Some(row) = rows.next()? {
            let kind: String = row.get(1)?;
            let text: String = row.get(2)?;
            entries.push(match kind.as_str() {
                "user" => Entry::User(text),
                "agent" => Entry::Agent(text),
                status => Entry::ToolCall {
                    title: text,
                    has_failed: status == "failed",
                },
            });
        }
        Ok(Some(SummaryInput {
            project_id,
            last_turn_id: last_ended_turn(&snapshot, chat_id)?,
            entries,
        }))
    }

    /// The chat's newest turn that has ended, when the chat has not been summed up since. `None` too when jdesk has had
    /// the chat summed up by itself for that turn before, and for a subagent in another agent, whose answer is in the chat
    /// that started it.
    pub fn turn_to_sum_up(&mut self, chat_id: &str) -> Result<Option<String>, StoreError> {
        let snapshot = self.connection.transaction()?;
        let Some(turn_id) = last_ended_turn(&snapshot, chat_id)? else {
            return Ok(None);
        };
        let is_known: bool = snapshot.query_row(
            "SELECT EXISTS (SELECT 1 FROM summary WHERE chat_id = ?1 AND last_turn_id = ?2)
               OR EXISTS (SELECT 1 FROM chat WHERE id = ?1
                            AND (auto_summary_turn_id = ?2 OR parent_chat_id IS NOT NULL))",
            [chat_id, turn_id.as_str()],
            |row| row.get(0),
        )?;
        Ok((!is_known).then_some(turn_id))
    }

    /// The saved layout of the panels. `None` until there is one.
    pub fn layout(&self) -> Result<Option<Layout>, StoreError> {
        let row = read_rows(&self.connection, Table::Layout, "", [])?.pop();
        Ok(match row {
            Some(Row::Layout(layout)) => Some(layout),
            _ => None,
        })
    }

    /// Every subagent of a chat, with the turns that started one or started a chat, and the chat's segments. `None` when there
    /// is no such chat.
    pub fn chat_subagents(&mut self, chat_id: &str) -> Result<Option<ChatRowsReply>, StoreError> {
        let snapshot = self.connection.transaction()?;
        if read_rows(&snapshot, Table::Chat, "WHERE id = ?1", [chat_id])?.is_empty() {
            return Ok(None);
        }
        let mut rows = Vec::new();
        for (table, rest) in [
            (Table::Segment, "WHERE chat_id = ?1 ORDER BY position"),
            (
                Table::Turn,
                "WHERE id IN (SELECT turn_id FROM subagent WHERE chat_id = ?1
                   UNION SELECT parent_turn_id FROM chat WHERE parent_chat_id = ?1)",
            ),
            (Table::Subagent, "WHERE chat_id = ?1 ORDER BY rowid"),
        ] {
            rows.extend(read_rows(&snapshot, table, rest, [chat_id])?);
        }
        Ok(Some(ChatRowsReply {
            change: change_number(&snapshot)?,
            rows,
        }))
    }

    /// What a chat that is about to wake has to know of its own past. `None` when there is no such chat.
    pub fn resume_point(&mut self, chat_id: &str) -> Result<Option<ResumePoint>, StoreError> {
        let snapshot = self.connection.transaction()?;
        let chat = read_rows(&snapshot, Table::Chat, "WHERE id = ?1", [chat_id])?.pop();
        let segment = read_rows(
            &snapshot,
            Table::Segment,
            "WHERE chat_id = ?1 ORDER BY position DESC LIMIT 1",
            [chat_id],
        )?
        .pop();
        let (Some(Row::Chat(chat)), Some(Row::Segment(segment))) = (chat, segment) else {
            return Ok(None);
        };

        // One `MAX` for each table, because SQLite finds that at the end of an index.
        let positions = union_of(&THREAD_TABLES, |table| {
            format!("SELECT MAX(position) AS position FROM {table} WHERE chat_id = ?1")
        });
        let last_in_thread: i64 = snapshot.query_row(
            &format!("SELECT COALESCE(MAX(position), 0) FROM ({positions})"),
            [chat_id],
            |row| row.get(0),
        )?;
        let last_turn: i64 = snapshot.query_row(
            "SELECT COALESCE(MAX(position), 0) FROM turn WHERE segment_id = ?1",
            [&segment.id],
            |row| row.get(0),
        )?;
        let last_in_queue: i64 = snapshot.query_row(
            "SELECT COALESCE(MAX(position), 0) FROM queued_prompt WHERE chat_id = ?1",
            [chat_id],
            |row| row.get(0),
        )?;
        let queue = read_rows(
            &snapshot,
            Table::QueuedPrompt,
            "WHERE chat_id = ?1 ORDER BY position",
            [chat_id],
        )?
        .into_iter()
        .filter_map(|row| match row {
            Row::QueuedPrompt(prompt) => Some(prompt),
            _ => None,
        })
        .collect();
        let standing_questions = snapshot
            .prepare_cached(
                "SELECT id FROM question WHERE chat_id = ?1 AND answered_at IS NULL AND request_id IS NULL
                 ORDER BY position",
            )?
            .query_map([chat_id], |row| row.get(0))?
            .collect::<Result<Vec<String>, rusqlite::Error>>()?;
        Ok(Some(ResumePoint {
            next: NextPositions {
                thread: last_in_thread + 1,
                turn: last_turn + 1,
            },
            queue,
            next_queue_position: last_in_queue + 1,
            standing_questions,
            chat,
            segment,
        }))
    }

    /// One more than the highest line number that a row of the segment was made from. It reads the ID of every such row.
    pub fn line_after_rows(&mut self, segment_id: &str) -> Result<i64, StoreError> {
        line_after_rows(&self.connection, segment_id)
    }

    /// The number of turns in the chat, without those that wrote a summary, and its calls that may be to a tool of an MCP
    /// server. One that was refused is left out.
    pub fn server_calls(&mut self, chat_id: &str) -> Result<(u32, Vec<CallInTurn>), StoreError> {
        let snapshot = self.connection.transaction()?;
        let turns = snapshot
            .prepare_cached(
                "SELECT COUNT(*) FROM turn JOIN segment ON segment.id = turn.segment_id
                 WHERE segment.chat_id = ?1 AND NOT segment.hidden AND turn.kind != 'summary'",
            )?
            .query_row([chat_id], |row| row.get(0))?;
        let mut query = snapshot.prepare_cached(
            "WITH numbered AS MATERIALIZED (
               SELECT turn.id, segment.agent, row_number() OVER (ORDER BY segment.position, turn.position) AS number
               FROM turn JOIN segment ON segment.id = turn.segment_id
               WHERE segment.chat_id = ?1 AND NOT segment.hidden AND turn.kind != 'summary'
             )
             SELECT numbered.agent, numbered.number, tool_call.title, tool_call.extra
             FROM tool_call JOIN numbered ON numbered.id = tool_call.turn_id
             WHERE tool_call.chat_id = ?1 AND tool_call.status != 'cancelled' AND tool_call.extra LIKE '%mcp%'",
        )?;
        let mut rows = query.query([chat_id])?;
        let mut calls = Vec::new();
        while let Some(row) = rows.next()? {
            let (agent, extra): (String, String) = (row.get(0)?, row.get(3)?);
            calls.push(CallInTurn {
                agent: serde_json::from_value(Value::from(agent)).map_err(StoreError::BadRow)?,
                turn: row.get(1)?,
                call: StoredCall {
                    title: row.get(2)?,
                    extra: serde_json::from_str(&extra).map_err(StoreError::BadRow)?,
                },
            });
        }
        Ok((turns, calls))
    }

    /// The chat's newest summary, unless summaries are off, and what the user and the agent said last. The messages stop once they have `bytes` bytes.
    /// What a subagent said is left out, and so is the turn that wrote a summary.
    pub fn past(&mut self, chat_id: &str, bytes: usize) -> Result<Past, StoreError> {
        let has_summaries = self.settings()?.summaries.is_on;
        let snapshot = self.connection.transaction()?;
        let summary = newest_summary(&snapshot, chat_id)?
            .pop()
            .filter(|_| has_summaries);
        let mut statement = snapshot.prepare_cached(
            "SELECT message.role = 'user', message.text FROM message
             JOIN turn ON turn.id = message.turn_id JOIN segment ON segment.id = turn.segment_id
             WHERE message.chat_id = ?1 AND message.role IN ('user', 'agent') AND message.subagent_id IS NULL
               AND turn.kind != 'summary' AND NOT segment.hidden
             ORDER BY message.position DESC",
        )?;
        let mut found = statement.query([chat_id])?;
        let mut messages = Vec::new();
        let mut total = 0;
        while let Some(row) = found.next()? {
            let is_user: bool = row.get(0)?;
            let text: String = row.get(1)?;
            total += text.len();
            messages.push(Said {
                role: if is_user { Role::User } else { Role::Agent },
                text,
            });
            if total >= bytes {
                break;
            }
        }
        messages.reverse();
        Ok(Past {
            summary: match summary {
                Some(Row::Summary(summary)) => Some(summary.raw),
                _ => None,
            },
            messages,
        })
    }

    /// What each segment's session offered, just as it was stored, in the order of the writes.
    pub fn stored_offers(&mut self) -> Result<Vec<StoredOffer>, StoreError> {
        let mut query = self.connection.prepare(
            "SELECT id, agent, coalesce(commands, 'null') AS commands, coalesce(options, 'null') AS options
             FROM segment WHERE commands IS NOT NULL OR options IS NOT NULL ORDER BY change, id",
        )?;
        let mut rows = query.query([])?;
        let mut found = Vec::new();
        while let Some(row) = rows.next()? {
            let agent = Value::String(row.get("agent")?);
            let agent = serde_json::from_value(agent).map_err(StoreError::BadRow)?;
            let read = |column: &str| -> Result<Value, StoreError> {
                let text: String = row.get(column)?;
                serde_json::from_str(&text).map_err(StoreError::BadRow)
            };
            found.push(StoredOffer {
                segment_id: row.get("id")?,
                agent,
                commands: read("commands")?,
                options: read("options")?,
            });
        }
        Ok(found)
    }

    /// The chats that were prepared and never started.
    pub fn prepared_chats(&self) -> Result<Vec<String>, StoreError> {
        let mut statement = self
            .connection
            .prepare("SELECT id FROM chat WHERE origin = 'prepared'")?;
        let ids = statement.query_map([], |row| row.get(0))?;
        Ok(ids.collect::<Result<Vec<String>, rusqlite::Error>>()?)
    }

    /// The segment with a session of the agent that was written last, with its chat. `None` before the first one.
    pub fn last_session(&mut self, agent: Agent) -> Result<Option<(Segment, Chat)>, StoreError> {
        let snapshot = self.connection.transaction()?;
        let segment = read_rows(
            &snapshot,
            Table::Segment,
            "WHERE agent = ?1 AND options IS NOT NULL
             AND (SELECT origin FROM chat WHERE id = segment.chat_id) IS NOT 'prepared'
             ORDER BY change DESC, id LIMIT 1",
            [agent.name()],
        )?
        .pop();
        let Some(Row::Segment(segment)) = segment else {
            return Ok(None);
        };
        let chat = read_rows(&snapshot, Table::Chat, "WHERE id = ?1", [&segment.chat_id])?.pop();
        Ok(match chat {
            Some(Row::Chat(chat)) => Some((segment, chat)),
            _ => None,
        })
    }

    /// The chat that has the prompt with this ID: in its queue, as the turn that the prompt became, or as a message that went
    /// into a turn.
    pub fn chat_of_prompt(&mut self, prompt_id: &str) -> Result<Option<String>, StoreError> {
        let chat_id = self
            .connection
            .query_row(
                "SELECT chat_id FROM queued_prompt WHERE id = ?1
                 UNION ALL
                 SELECT segment.chat_id FROM turn JOIN segment ON segment.id = turn.segment_id
                 WHERE turn.id = ?1
                 UNION ALL
                 SELECT chat_id FROM message WHERE id = ?1 || '-message'",
                [prompt_id],
                |row| row.get(0),
            )
            .optional()?;
        Ok(chat_id)
    }

    /// The approval or the question with this ID.
    pub fn agent_request(
        &mut self,
        table: Table,
        id: &str,
    ) -> Result<Option<OpenRequest>, StoreError> {
        let row = read_rows(&self.connection, table, "WHERE id = ?1", [id])?.pop();
        Ok(match row {
            Some(Row::Approval(row)) => Some(OpenRequest {
                chat_id: row.chat_id,
                answered_at: row.answered_at,
                options: row.options,
                standing_message: None,
            }),
            Some(Row::Question(row)) => Some(OpenRequest {
                chat_id: row.chat_id,
                answered_at: row.answered_at,
                options: row.options,
                standing_message: row.request_id.is_none().then_some(row.message),
            }),
            _ => None,
        })
    }

    /// A page of the rows written after the change number `since`, the oldest change first.
    /// The page holds `limit` rows, and more when its last write touched more.
    pub fn changes(&mut self, since: i64, limit: u32) -> Result<ChangesSinceReply, StoreError> {
        let snapshot = self.connection.transaction()?;
        let newest = change_number(&snapshot)?;

        // The rows of one write share its number, so the page is cut at a number and not at a row.
        let mut changes = union_of(&TABLES, |table| {
            format!("SELECT change FROM {table} WHERE change > ?1")
        });
        changes.push_str(" UNION ALL SELECT change FROM deleted_chat WHERE change > ?1");
        let last: i64 = snapshot
            .prepare_cached(&format!("{changes} ORDER BY change LIMIT 1 OFFSET ?2"))?
            .query_row((since, limit - 1), |row| row.get(0))
            .optional()?
            .unwrap_or(newest);

        let mut rows = Vec::new();
        for table in TABLES {
            rows.extend(read_rows(
                &snapshot,
                table,
                "WHERE change > ?1 AND change <= ?2",
                (since, last),
            )?);
        }
        rows.sort_by_key(Row::change);
        Ok(ChangesSinceReply {
            change: last,
            rows,
            gone: deleted_between(&snapshot, since, last)?,
            more: last < newest,
        })
    }
}

/// A row made from a line has the ID `<segment>-<number>-<table>`.
fn line_after_rows(connection: &Connection, segment_id: &str) -> Result<i64, StoreError> {
    let tables = TABLES.map(Table::name);
    let mut after = 0;
    for table in tables {
        // `.` is the character that follows `-`. The cast reads the digits up to the next `-`.
        let sql = format!(
            "SELECT COALESCE(MAX(CAST(substr(id, length(?1) + 2) AS INTEGER)) + 1, 0) FROM {table}
             WHERE id > ?1 || '-' AND id < ?1 || '.'"
        );
        let after_table: i64 = connection
            .prepare_cached(&sql)?
            .query_row([segment_id], |row| row.get(0))?;
        after = after.max(after_table);
    }
    Ok(after)
}

/// One query for each table, joined with `UNION ALL`.
fn union_of(tables: &[Table], query: impl Fn(&str) -> String) -> String {
    let queries: Vec<String> = tables.iter().map(|table| query(table.name())).collect();
    queries.join(" UNION ALL ")
}

/// The rows a chat's state is read from: its newest segment, its newest turn with that turn's segment,
/// its newest summary, and its open approvals and questions.
fn state_of_chat(connection: &Connection, chat_id: &str) -> Result<Vec<Row>, StoreError> {
    let turn = read_rows(
        connection,
        Table::Turn,
        "WHERE id = (SELECT id FROM turn WHERE segment_id = (
           SELECT segment.id FROM segment
           WHERE chat_id = ?1 AND EXISTS (SELECT 1 FROM turn WHERE segment_id = segment.id)
           ORDER BY position DESC LIMIT 1
         ) ORDER BY position DESC LIMIT 1)",
        [chat_id],
    )?;
    let segment_of_turn = match turn.first() {
        Some(Row::Turn(turn)) => turn.segment_id.as_str(),
        _ => "",
    };
    let mut rows = read_rows(
        connection,
        Table::Segment,
        "WHERE id = ?2 OR id = (SELECT id FROM segment WHERE chat_id = ?1 ORDER BY position DESC LIMIT 1)
         ORDER BY position",
        (chat_id, segment_of_turn),
    )?;
    rows.extend(turn);
    rows.extend(newest_summary(connection, chat_id)?);
    for table in [Table::Approval, Table::Question] {
        rows.extend(read_rows(
            connection,
            table,
            "WHERE chat_id = ?1 AND answered_at IS NULL ORDER BY position",
            [chat_id],
        )?);
    }
    Ok(rows)
}

/// The chat's newest turn that has ended, without the turns that wrote a summary.
pub(crate) fn last_ended_turn(
    connection: &Connection,
    chat_id: &str,
) -> Result<Option<String>, StoreError> {
    let turn_id = connection
        .prepare_cached(
            "SELECT turn.id FROM turn JOIN segment ON segment.id = turn.segment_id
             WHERE segment.chat_id = ?1 AND turn.kind != 'summary' AND turn.ended_at IS NOT NULL
               AND NOT segment.hidden
             ORDER BY segment.position DESC, turn.position DESC LIMIT 1",
        )?
        .query_row([chat_id], |row| row.get(0))
        .optional()?;
    Ok(turn_id)
}

/// The chat's newest summary. Empty when it has none.
pub(crate) fn newest_summary(
    connection: &Connection,
    chat_id: &str,
) -> Result<Vec<Row>, StoreError> {
    let newest = "WHERE chat_id = ?1 ORDER BY change DESC LIMIT 1";
    read_rows(connection, Table::Summary, newest, [chat_id])
}

/// The turns that `rows` belong to, with their segments, subagents and usage.
fn turns_of_rows(connection: &Connection, rows: &[Row]) -> Result<Vec<Row>, StoreError> {
    let turn_ids: BTreeSet<&str> = rows.iter().filter_map(Row::turn_id).collect();
    let mut turns = Vec::new();
    let mut parts = Vec::new();
    for turn_id in turn_ids {
        turns.extend(read_rows(
            connection,
            Table::Turn,
            "WHERE id = ?1",
            [turn_id],
        )?);
        for table in [Table::Subagent, Table::Usage] {
            parts.extend(read_rows(
                connection,
                table,
                "WHERE turn_id = ?1",
                [turn_id],
            )?);
        }
    }

    let segment_ids: BTreeSet<&str> = turns
        .iter()
        .filter_map(|row| match row {
            Row::Turn(turn) => Some(turn.segment_id.as_str()),
            _ => None,
        })
        .collect();
    let mut related = Vec::new();
    for segment_id in segment_ids {
        related.extend(read_rows(
            connection,
            Table::Segment,
            "WHERE id = ?1",
            [segment_id],
        )?);
    }
    related.extend(turns);
    related.extend(parts);
    Ok(related)
}

#[cfg(test)]
mod tests {
    use jdesk_core::options::SessionOptions;
    use std::collections::BTreeMap;

    use jdesk_core::record::{ChatStatus, Patch, TurnStatus};
    use proptest::prelude::*;
    use serde_json::json;

    use super::*;
    use crate::Database;
    use crate::testing::{
        approval, chat, folder, message, patch, queued_prompt, segment, summary, tool_call, turn,
    };

    #[test]
    fn a_chat_is_summed_up_once_for_its_newest_turn() {
        let (_parent, mut database, mut reader) = store_with(&[
            chat("one", 1),
            segment("s-1", "one", 1),
            segment("s-2", "one", 2),
            turn("old", "s-1", 2),
            turn("new", "s-2", 1),
        ]);
        let ended = |id: &str| patch(Table::Turn, id, json!({ "status": "ended", "ended_at": 2 }));
        let read_to = |id: &str| patch(Table::Summary, id, json!({ "last_turn_id": id }));
        let mut turn_after = |patches: &[Patch]| {
            database.write(patches).unwrap();
            reader.turn_to_sum_up("one").unwrap()
        };
        assert_eq!(turn_after(&[segment("s-3", "one", 3)]), None);
        assert_eq!(turn_after(&[ended("old")]).as_deref(), Some("old"));
        assert_eq!(turn_after(&[summary("old", "one"), read_to("old")]), None);
        assert_eq!(turn_after(&[ended("new")]).as_deref(), Some("new"));
        let tried = json!({ "auto_summary_turn_id": "new" });
        assert_eq!(turn_after(&[patch(Table::Chat, "one", tried)]), None);

        // What the agent did when it was asked for a summary is no new turn.
        let asked = patch(Table::Turn, "asked", json!({ "kind": "summary" }));
        assert_eq!(
            turn_after(&[turn("asked", "s-2", 2), asked, ended("asked")]),
            None
        );

        let next = [turn("next", "s-2", 3), ended("next")];
        assert_eq!(turn_after(&next).as_deref(), Some("next"));
        let started_by = json!({ "parent_chat_id": "two" });
        let is_child = [chat("two", 1), patch(Table::Chat, "one", started_by)];
        assert_eq!(turn_after(&is_child), None);
    }

    fn id(row: &Row) -> &str {
        match row {
            Row::Chat(row) => &row.id,
            Row::Project(row) => &row.id,
            Row::Segment(row) => &row.id,
            Row::Turn(row) => &row.id,
            Row::Message(row) => &row.id,
            Row::ToolCall(row) => &row.id,
            Row::Subagent(row) => &row.id,
            Row::Approval(row) => &row.id,
            Row::Question(row) => &row.id,
            Row::Summary(row) => &row.id,
            Row::Usage(row) => &row.id,
            Row::Layout(row) => &row.id,
            Row::Artefact(row) => &row.id,
            Row::ArtefactVersion(row) => &row.id,
            Row::OutsideSession(row) => &row.id,
            Row::QueuedPrompt(row) => &row.id,
        }
    }

    fn ids(rows: &[Row]) -> Vec<&str> {
        rows.iter().map(id).collect()
    }

    /// The database, a reader and the folder that holds both, with the rows written one patch at a time.
    fn store_with(patches: &[Patch]) -> (tempfile::TempDir, Database, Reader) {
        let parent = tempfile::tempdir().unwrap();
        let folder = folder(&parent);
        let mut database = Database::open(&folder).unwrap();
        for patch in patches {
            database.write(std::slice::from_ref(patch)).unwrap();
        }
        let reader = Reader::open(&folder).unwrap();
        (parent, database, reader)
    }

    #[test]
    fn a_reader_can_not_write() {
        let (_parent, _database, reader) = store_with(&[chat("one", 1)]);
        reader.ping().unwrap();
        assert!(reader.connection.execute("DELETE FROM chat", []).is_err());
    }

    #[test]
    fn lists_table_sizes() {
        let (_parent, _database, reader) = store_with(&[]);
        let sizes = reader.table_sizes().unwrap();
        assert!(
            sizes
                .iter()
                .any(|size| size.name == "meta" && size.bytes > 0)
        );
    }

    #[test]
    fn a_chat_has_each_agent_it_used_once_with_the_newest_first() {
        let by = |id: &str, position: i64, agent: &str| {
            let mut segment = segment(id, "one", position);
            segment.fields.insert("agent".to_string(), json!(agent));
            segment
        };
        let mut hidden = by("hidden", 3, "antigravity");
        hidden.fields.insert("hidden".to_string(), json!(true));
        let (_parent, _database, reader) = store_with(&[
            chat("one", 1),
            chat("two", 2),
            by("first", 1, "claude"),
            by("second", 2, "codex"),
            hidden,
            by("last", 4, "claude"),
        ]);
        let agents =
            |id: &str| match &read_rows(&reader.connection, Table::Chat, "WHERE id = ?1", [id])
                .unwrap()[..]
            {
                [Row::Chat(chat)] => json!(chat.agents),
                rows => panic!("not one chat: {rows:?}"),
            };
        assert_eq!(agents("one"), json!(["claude", "codex"]));
        assert_eq!(agents("two"), json!([]));
    }

    #[test]
    fn the_chat_list_brings_what_a_state_is_read_from() {
        let (_parent, _database, mut reader) = store_with(&[
            chat("one", 1),
            chat("two", 2),
            segment("one-old", "one", 1),
            turn("one-first", "one-old", 1),
            turn("one-second", "one-old", 2),
            // Handed over, with no turn yet.
            segment("one-new", "one", 2),
            tool_call("one-call", "one", "one-second", 1),
            approval("one-answered", "one", "one-second", 2),
            patch(
                Table::Approval,
                "one-answered",
                json!({ "answered_at": 9, "answer": "allow" }),
            ),
            approval("one-open", "one", "one-second", 3),
            queued_prompt("one-waiting", "one", 1),
            summary("one-summary-old", "one"),
            summary("one-summary", "one"),
        ]);

        let page = reader.chats(None, 10, None).unwrap();

        assert_eq!(
            ids(&page.rows),
            [
                "two",
                "one",
                "one-old",
                "one-new",
                "one-second",
                "one-summary",
                "one-open"
            ]
        );
        assert_eq!(page.next, None);
        assert_eq!(page.change, 13);
    }

    #[test]
    fn a_chat_tells_how_it_goes_with_what_another_chat_asked_and_the_other_waits_with_it() {
        let started_by = json!({ "parent_chat_id": "one", "parent_turn_id": "t" });
        let mut asked = queued_prompt("asked", "child", 1);
        asked
            .fields
            .insert("text".to_string(), json!("Check the rope"));
        let (_parent, mut database, _) = store_with(&[
            chat("one", 1),
            segment("s", "one", 1),
            turn("t", "s", 1),
            chat("child", 2),
            patch(Table::Chat, "child", started_by),
            segment("cs", "child", 1),
            asked,
        ]);
        // The rows of a write, by ID.
        let mut write = |patches: &[Patch]| -> BTreeMap<String, Chat> {
            let rows = database.write(patches).unwrap().rows.into_iter();
            let chats = rows.filter_map(|row| match row {
                Row::Chat(chat) => Some((chat.id.clone(), chat)),
                _ => None,
            });
            chats.collect()
        };
        let set = |id: &str, fields: Value| patch(Table::Chat, id, fields);

        let chats = write(&[set("child", json!({ "state": "approval" }))]);
        let child = chats["child"].child.as_ref().unwrap();
        assert_eq!(
            (child.prompt.as_str(), child.status, child.started_at),
            ("Check the rope", TurnStatus::Running, 1)
        );
        assert_eq!(child.parent_turn_id, "t");
        assert_eq!(chats["one"].state, ChatStatus::Approval);
        assert_eq!(chats["one"].child, None);

        let chats = write(&[set(
            "child",
            json!({ "state": "idle", "last_error": "It is not there." }),
        )]);
        let child = chats["child"].child.as_ref().unwrap();
        assert_eq!(child.status, TurnStatus::Failed);
        assert_eq!(chats["one"].state, ChatStatus::Idle);

        // Only the first turn counts.
        let mut said = message("m", "child", "first", 1);
        said.fields.insert("role".to_string(), json!("user"));
        let chats = write(&[
            turn("first", "cs", 1),
            patch(
                Table::Turn,
                "first",
                json!({ "status": "ended", "ended_at": 5 }),
            ),
            said,
            turn("second", "cs", 2),
            set("child", json!({ "last_error": null })),
        ]);
        let child = chats["child"].child.as_ref().unwrap();
        assert_eq!(
            (child.prompt.as_str(), child.status, child.ended_at),
            ("Done.", TurnStatus::Ended, Some(5))
        );
    }

    #[test]
    fn the_last_session_of_an_agent_is_the_one_written_last() {
        let (_parent, mut database, mut reader) = store_with(&[
            chat("one", 1),
            segment("a", "one", 1),
            segment("b", "one", 2),
        ]);
        for (id, time) in [("a", 9), ("b", 5)] {
            let fields = json!({ "started_at": time, "options": SessionOptions::default() });
            database
                .write(&[patch(Table::Segment, id, fields)])
                .unwrap();
        }
        let (segment, _) = reader.last_session(Agent::Claude).unwrap().unwrap();
        assert_eq!(segment.id, "b");
        assert_eq!(reader.last_session(Agent::Codex).unwrap(), None);
    }

    #[test]
    fn a_page_of_history_brings_the_turns_of_its_rows_only() {
        let (_parent, _database, mut reader) = store_with(&[
            chat("one", 1),
            segment("s", "one", 1),
            turn("t1", "s", 1),
            turn("t2", "s", 2),
            message("m1", "one", "t1", 1),
            message("m2", "one", "t2", 2),
            patch(
                Table::Subagent,
                "child",
                json!({ "chat_id": "one", "turn_id": "t2", "state": "running", "started_at": 1 }),
            ),
            patch(Table::Usage, "u1", json!({ "turn_id": "t1", "cost": 0.5 })),
        ]);

        let newest = reader.history("one", None, 1).unwrap().unwrap();
        assert_eq!(ids(&newest.rows), ["m2", "s", "t2", "child"]);
        assert_eq!(newest.before, Some(2));

        let oldest = reader.history("one", newest.before, 1).unwrap().unwrap();
        assert_eq!(ids(&oldest.rows), ["m1", "s", "t1", "u1"]);
        assert_eq!(oldest.before, None);
    }

    #[test]
    fn the_newest_page_of_history_brings_what_still_waits_for_an_answer() {
        let waits = json!({
            "chat_id": "one", "turn_id": "t1", "position": 1, "request_id": 1, "kind": "execute",
            "title": "Run it", "options": [], "asked_at": 1,
        });
        let (_parent, _database, mut reader) = store_with(&[
            chat("one", 1),
            segment("s", "one", 1),
            turn("t1", "s", 1),
            patch(Table::Approval, "open", waits),
            message("m2", "one", "t1", 2),
            message("m3", "one", "t1", 3),
        ]);
        let newest = reader.history("one", None, 1).unwrap().unwrap();
        assert_eq!(ids(&newest.rows), ["m3", "s", "t1", "open"]);
        let older = reader.history("one", newest.before, 1).unwrap().unwrap();
        assert_eq!(ids(&older.rows), ["m2", "s", "t1"]);
    }

    #[test]
    fn a_subagent_names_the_one_that_started_it() {
        let subagent = |id: &str, chat_id: &str, turn_id: &str, session_id: &str, extra: Value| {
            patch(
                Table::Subagent,
                id,
                json!({ "chat_id": chat_id, "turn_id": turn_id, "agent_session_id": session_id, "state": "running",
                        "started_at": 1, "extra": extra }),
            )
        };
        let (_parent, _database, mut reader) = store_with(&[
            chat("one", 1),
            chat("two", 2),
            segment("s", "one", 1),
            turn("t1", "s", 1),
            message("m1", "one", "t1", 1),
            segment("s2", "two", 1),
            turn("t2", "s2", 1),
            subagent("same-name-elsewhere", "two", "t2", "outer", json!({})),
            subagent(
                "outer",
                "one",
                "t1",
                "outer",
                json!({ "chosen": { "model": "opus" } }),
            ),
            subagent(
                "inner",
                "one",
                "t1",
                "inner",
                json!({ "parentSessionId": "outer" }),
            ),
        ]);

        let page = reader.history("one", None, 10).unwrap().unwrap();
        let mut subagents: Vec<_> = page
            .rows
            .into_iter()
            .filter_map(|row| match row {
                Row::Subagent(row) => Some((row.id, row.parent_subagent_id, row.model)),
                _ => None,
            })
            .collect();
        subagents.sort();
        assert_eq!(
            subagents,
            [
                ("inner".to_string(), Some("outer".to_string()), None),
                ("outer".to_string(), None, Some("opus".to_string())),
            ]
        );
    }

    /// The columns of a subagent that are read from other rows.
    fn shown_of_subagents(rows: &[Row]) -> Vec<(&str, i64, Option<&str>, Option<&str>)> {
        let shown = rows.iter().filter_map(|row| match row {
            Row::Subagent(row) => Some((
                row.id.as_str(),
                row.position.unwrap(),
                row.prompt_start.as_deref(),
                row.answer_start.as_deref(),
            )),
            _ => None,
        });
        shown.collect()
    }

    #[test]
    fn every_subagent_comes_with_its_place_and_how_its_prompt_and_answer_start() {
        let said = |id: &str, turn_id: &str, position: i64, fields: Value| {
            [
                message(id, "one", turn_id, position),
                patch(Table::Message, id, fields),
            ]
        };
        let subagent = |id: &str, turn_id: &str, state: &str, call: Value| {
            let fields = json!({ "chat_id": "one", "turn_id": turn_id, "agent_tool_id": call, "state": state, "started_at": 1 });
            patch(Table::Subagent, id, fields)
        };
        let of = |id: &str, role: &str, text: &str| json!({ "subagent_id": id, "role": role, "text": text });
        let long = "é".repeat(301);
        let mut rows = vec![
            chat("one", 1),
            segment("s", "one", 1),
            turn("t1", "s", 1),
            turn("t2", "s", 2),
            turn("t3", "s", 3),
        ];
        rows.extend(said("p1", "t1", 1, json!({ "role": "user", "text": long })));
        rows.extend(said("p2", "t2", 10, json!({ "role": "user" })));
        rows.extend([
            // Its call has the place, and it says what it was asked and what it found.
            subagent("called", "t1", "idle", json!("launch")),
            tool_call("launch", "one", "t1", 2),
            patch(
                Table::ToolCall,
                "launch",
                json!({ "agent_tool_id": "launch" }),
            ),
            // It names no call.
            subagent("alone", "t1", "running", Value::Null),
            // Nothing is said of what it was asked.
            subagent("silent", "t1", "idle", Value::Null),
            tool_call("its-call", "one", "t1", 8),
            patch(
                Table::ToolCall,
                "its-call",
                json!({ "subagent_id": "silent" }),
            ),
        ]);
        rows.extend(said("a", "t1", 3, of("called", "user", "Count them")));
        rows.extend(said("b", "t1", 4, of("called", "agent", "I start")));
        rows.extend(said("c", "t1", 5, of("called", "agent", "Twelve")));
        rows.extend(said("d", "t1", 6, of("alone", "user", "Label them")));
        rows.extend(said("e", "t1", 7, of("alone", "agent", "I start")));
        // A chat that the third turn started.
        rows.push(chat("child", 2));
        let started_by = json!({ "parent_chat_id": "one", "parent_turn_id": "t3" });
        rows.push(patch(Table::Chat, "child", started_by));
        let (_parent, _database, mut reader) = store_with(&rows);

        let reply = reader.chat_subagents("one").unwrap().unwrap();
        assert_eq!(
            shown_of_subagents(&reply.rows),
            [
                ("called", 2, Some("Count them"), Some("Twelve")),
                ("alone", 6, Some("Label them"), None),
                ("silent", 8, None, None),
            ]
        );
        let turns: Vec<(&str, Option<usize>)> = reply
            .rows
            .iter()
            .filter_map(|row| match row {
                Row::Turn(row) => {
                    let start = row.prompt_start.as_ref();
                    Some((row.id.as_str(), start.map(|text| text.chars().count())))
                }
                _ => None,
            })
            .collect();
        assert_eq!(turns, [("t1", Some(300)), ("t3", None)]);
        assert_eq!(reader.chat_subagents("none").unwrap(), None);
    }

    #[test]
    fn a_chat_that_does_not_exist_has_no_history_and_an_empty_one_has_an_empty_page() {
        let (_parent, _database, mut reader) = store_with(&[chat("one", 1)]);
        assert_eq!(reader.history("none", None, 10).unwrap(), None);
        let page = reader.history("one", None, 10).unwrap().unwrap();
        assert_eq!((page.rows.len(), page.before), (0, None));
    }

    #[test]
    fn a_chat_resumes_after_its_last_row_of_any_kind() {
        let (_parent, _database, mut reader) = store_with(&[
            chat("one", 1),
            segment("old", "one", 1),
            segment("new", "one", 2),
            turn("t1", "old", 1),
            turn("t2", "old", 2),
            message("m", "one", "t1", 1),
            approval("a", "one", "t2", 7),
            tool_call("c", "one", "t2", 6),
            queued_prompt("later", "one", 2),
            queued_prompt("first", "one", 1),
        ]);

        let resume = reader.resume_point("one").unwrap().unwrap();
        assert_eq!(resume.segment.id, "new");
        assert_eq!(resume.next, NextPositions { thread: 8, turn: 1 });
        let queue: Vec<&str> = resume
            .queue
            .iter()
            .map(|prompt| prompt.id.as_str())
            .collect();
        assert_eq!(queue, ["first", "later"]);
        assert_eq!(resume.next_queue_position, 3);
        assert_eq!(reader.resume_point("none").unwrap(), None);
    }

    #[test]
    fn a_line_number_that_a_row_was_made_from_is_known() {
        let (_parent, _database, mut reader) = store_with(&[
            chat("one", 1),
            segment("s", "one", 1),
            turn("s-9-turn", "s", 1),
            message("s-10-message", "one", "s-9-turn", 1),
            // Neither is a row of this segment's lines.
            message("s2-70-message", "one", "s-9-turn", 2),
            message("prompt-message", "one", "s-9-turn", 3),
        ]);
        assert_eq!(reader.line_after_rows("s").unwrap(), 11);
    }

    #[test]
    fn a_row_changed_twice_comes_once_with_its_latest_values() {
        let (_parent, _database, mut reader) = store_with(&[
            chat("one", 1),
            chat("two", 2),
            patch(Table::Chat, "one", json!({ "title": "Lists" })),
        ]);

        let page = reader.changes(0, 10).unwrap();
        assert_eq!(ids(&page.rows), ["two", "one"]);
        assert_eq!((page.change, page.more), (3, false));

        let nothing = reader.changes(3, 10).unwrap();
        assert_eq!((nothing.rows.len(), nothing.change), (0, 3));
    }

    /// A chat's thread: for each row, whether it is a tool call, and how far it is from the row before.
    /// A step of zero gives two rows one position.
    fn threads() -> impl Strategy<Value = Vec<(bool, i64)>> {
        proptest::collection::vec((any::<bool>(), 0i64..3), 0..30)
    }

    #[test]
    fn the_list_leaves_out_the_chats_of_a_hidden_folder_and_no_others() {
        let parent = tempfile::tempdir().unwrap();
        let folder = folder(&parent);
        let mut database = Database::open(&folder).unwrap();
        for (id, path) in [
            ("in", "/work/scratch"),
            ("inside", "/work/scratch/a"),
            ("beside", "/work/scratch-2"),
            ("above", "/work"),
        ] {
            let fields = json!({ "folder": path });
            let rows = [chat(id, 1), patch(Table::Chat, id, fields)];
            database.write(&rows).unwrap();
        }
        let mut reader = Reader::open(&folder).unwrap();
        let page = reader.chats(None, 10, Some("/work/scratch")).unwrap();
        assert_eq!(ids(&page.rows), ["above", "beside"]);
    }

    proptest! {
        #![proptest_config(ProptestConfig::with_cases(48))]

        #[test]
        fn walking_the_history_gives_each_row_once_in_order(thread in threads(), limit in 1u32..12) {
            let mut patches = vec![
                chat("one", 1),
                segment("s", "one", 1),
                turn("t", "s", 1),
                // Another chat's row at a position in range.
                chat("two", 2),
                message("other", "two", "t", 3),
            ];
            let mut expected = Vec::new();
            let mut position = 0;
            for (index, (is_tool_call, step)) in thread.iter().enumerate() {
                position += step;
                let id = format!("row-{index}");
                patches.push(if *is_tool_call {
                    tool_call(&id, "one", "t", position)
                } else {
                    message(&id, "one", "t", position)
                });
                expected.push((position, id));
            }
            let (_parent, _database, mut reader) = store_with(&patches);

            let mut walked = Vec::new();
            let mut before = None;
            loop {
                let page = reader.history("one", before, limit).unwrap().unwrap();
                let in_thread: Vec<(i64, String)> = page.rows.iter().filter_map(|row| Some((row.thread_position()?, id(row).to_string()))).collect();
                let count = in_thread.len();
                walked.extend(in_thread);
                before = page.before;
                if before.is_none() {
                    break;
                }
                prop_assert!(count >= limit as usize);
            }

            prop_assert!(walked.is_sorted_by(|earlier, later| earlier.0 >= later.0));
            walked.sort();
            expected.sort();
            prop_assert_eq!(walked, expected);
        }

        /// Each write is news of one of eight chats, at any time. Five more chats are made in one write before that.
        #[test]
        fn walking_the_chat_list_gives_each_chat_once_in_the_order_of_the_writes(news in proptest::collection::vec((0usize..8, 0i64..6), 0..30), limit in 1u32..12) {
            let first: Vec<Patch> = (0..5).map(|number| chat(&format!("first-{number}"), 9)).collect();
            let (_parent, mut database, mut reader) = store_with(&first);
            let mut expected: Vec<String> = first.into_iter().map(|chat| chat.id).collect();
            for (number, time) in news {
                let chat = chat(&format!("chat-{number}"), time);
                database.write(std::slice::from_ref(&chat)).unwrap();
                // This is no activity.
                database.write(&[patch(Table::Chat, "first-0", json!({ "title": "Lists" }))]).unwrap();
                expected.retain(|id| *id != chat.id);
                expected.push(chat.id);
            }
            expected.reverse();

            let mut walked = Vec::new();
            let mut after = None;
            loop {
                let page = reader.chats(after.as_ref(), limit, None).unwrap();
                walked.extend(page.rows.into_iter().filter_map(|row| match row {
                    Row::Chat(chat) => Some(chat.id),
                    _ => None,
                }));
                let Some(next) = page.next else {
                    break;
                };
                after = Some(ListPlace::from_cursor(&next).unwrap());
            }
            prop_assert_eq!(walked, expected);
        }

        #[test]
        fn walking_the_changes_gives_each_row_after_the_number_once(sizes in proptest::collection::vec(1usize..6, 0..12), since in 0i64..13, limit in 1u32..12) {
            let (_parent, mut database, mut reader) = store_with(&[]);
            let mut expected = Vec::new();
            for (index, size) in sizes.iter().enumerate() {
                let chats: Vec<Patch> = (0..*size).map(|number| chat(&format!("{index}-{number}"), 1)).collect();
                let written = database.write(&chats).unwrap();
                if written.change > since {
                    expected.extend(chats.into_iter().map(|chat| (written.change, chat.id)));
                }
            }

            let mut walked = Vec::new();
            let mut from = since;
            loop {
                let page = reader.changes(from, limit).unwrap();
                walked.extend(page.rows.iter().map(|row| (row.change(), id(row).to_string())));
                from = page.change;
                if !page.more {
                    break;
                }
            }

            prop_assert!(walked.is_sorted_by(|earlier, later| earlier.0 <= later.0));
            walked.sort();
            expected.sort();
            prop_assert_eq!(walked, expected);
        }
    }
}
