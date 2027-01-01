//! The sessions that an agent has and jdesk did not start, and the chats that they become.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::PathBuf;
use std::sync::Arc;

use jdesk_core::api::Gone;
use jdesk_core::change::{RecordWrite, ToolKey};
use jdesk_core::known::{IDs, KnownItems, item_key};
use jdesk_core::outside::HistoryPlace;
use jdesk_core::record::{Agent, OutsideSession, Patch, Role, Row, Table};
use jdesk_core::recorder::EarlierRows;
use rusqlite::{Connection, OptionalExtension};
use serde_json::{Map, Value, json};

use crate::rebuild::add_rebuilt_rows;
use crate::tables::read_rows;
use crate::write::{apply, change_number, place_by_time, set_change_number};
use crate::{ContentStore, DataFolder, Database, Reader, RecordWriter, StoreError, Written};

/// The sessions of an agent that a list of outside ones leaves out, by the agent's own ID.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct KnownSessions {
    /// Those that jdesk started.
    pub own: BTreeSet<String>,
    /// Those whose chat was deleted.
    pub deleted: BTreeSet<String>,
}

/// A history to put in a chat as a segment of its own.
#[derive(Debug, Clone)]
pub struct NewHistory {
    /// The new chat, or what changes in one that is there.
    pub chat: Patch,
    pub segment: Patch,
    pub session: Patch,
    /// The segment that the new one takes the place of. It is hidden, unless it holds more than the new one. One with
    /// messages only is deleted.
    pub replaces: Option<String>,
}

/// A history whose rows are made and wait in a database file of their own. The file goes when this is dropped.
#[derive(Debug)]
pub struct HistoryCopy {
    history: NewHistory,
    file: PathBuf,
}

impl Drop for HistoryCopy {
    fn drop(&mut self) {
        // One that stays is deleted at the helper's next start.
        let _ = fs::remove_file(&self.file);
    }
}

impl NewHistory {
    /// Makes the rows of the history. It is slow, so call it on a blocking thread. `at` is in UTC milliseconds.
    pub fn build(
        self,
        folder: &DataFolder,
        contents: &Arc<ContentStore>,
        writes: Vec<RecordWrite>,
        at: i64,
    ) -> Result<HistoryCopy, StoreError> {
        let copy = HistoryCopy {
            file: folder.spool().join(format!("{}.sqlite", self.segment.id)),
            history: self,
        };
        let mut database = Database::open_scratch(&copy.file)?;
        let NewHistory { chat, segment, .. } = &copy.history;
        let only_needed =
            json!({ "folder": "", "origin": "outside", "created_at": at, "last_activity_at": at });
        let parent = Patch {
            table: Table::Chat,
            id: chat.id.clone(),
            fields: into_fields(only_needed),
        };
        database.write(&[parent, segment.clone()])?;
        RecordWriter::new(Arc::clone(contents)).apply(&mut database, writes, at)?;
        Ok(copy)
    }
}

impl Database {
    /// Puts the history in its chat, all or nothing. A chat that is there already gets a higher generation.
    /// Fails with `ReadAlready` when the session has become a chat in the meantime, or the segment to replace is no longer
    /// the chat's newest one.
    pub fn add_history(&mut self, copy: &HistoryCopy) -> Result<Written, StoreError> {
        let file = copy.file.display().to_string();
        self.with_rebuilt(&file, |database| database.add_segment(&copy.history))
    }

    fn add_segment(&mut self, history: &NewHistory) -> Result<Written, StoreError> {
        let NewHistory {
            chat,
            segment,
            session,
            replaces,
        } = history;
        let transaction = self.connection.transaction()?;
        let change = change_number(&transaction)? + 1;
        let is_new: bool = !transaction
            .prepare("SELECT 1 FROM chat WHERE id = ?1")?
            .exists([&chat.id])?;
        if !is_current(&transaction, history, is_new)? {
            return Err(StoreError::ReadAlready);
        }
        let messages = match replaces {
            Some(old) => take_messages_only(&transaction, old)?,
            None => None,
        };
        for patch in [chat, segment, session] {
            apply(&transaction, patch, change)?;
        }
        add_rebuilt_rows(&transaction, change)?;
        if let Some(ids) = &messages {
            keep_message_ids(&transaction, &segment.id, ids)?;
        }
        transaction.execute(
            "UPDATE main.segment AS new SET options = read.options, commands = read.commands, extra = read.extra
             FROM rebuilt.segment AS read WHERE read.id = new.id AND new.id = ?1",
            [&segment.id],
        )?;
        transaction.execute(
            "UPDATE main.chat AS old SET
               title = COALESCE(read.title, old.title),
               activity = COALESCE(read.activity, old.activity),
               generation = old.generation + ?2
             FROM rebuilt.chat AS read WHERE read.id = old.id AND old.id = ?1",
            (&chat.id, i64::from(!is_new)),
        )?;
        if let Some(old) = replaces
            && messages.is_none()
            && length(&transaction, old)? <= length(&transaction, &segment.id)?
        {
            let hidden = "UPDATE segment SET hidden = 1, change = ?2 WHERE id = ?1";
            transaction.execute(hidden, (old, change))?;
        }
        place_by_time(&transaction, &chat.id)?;
        set_change_number(&transaction, change)?;

        let mut rows = read_rows(&transaction, Table::Chat, "WHERE id = ?1", [&chat.id])?;
        let gone = rows
            .iter()
            .filter_map(|row| match row {
                Row::Chat(chat) if !is_new => Some(Gone {
                    chat_id: chat.id.clone(),
                    generation: chat.generation,
                    change,
                }),
                _ => None,
            })
            .collect();
        for (table, rest, id) in [
            (Table::Segment, "WHERE chat_id = ?1", &chat.id),
            (Table::OutsideSession, "WHERE id = ?1", &session.id),
        ] {
            rows.extend(read_rows(&transaction, table, rest, [id])?);
        }
        transaction.commit()?;
        Ok(Written { change, rows, gone })
    }
}

fn is_current(
    connection: &Connection,
    history: &NewHistory,
    is_new: bool,
) -> Result<bool, StoreError> {
    if is_new {
        let is_chat = connection
            .prepare_cached("SELECT 1 FROM outside_session WHERE id = ?1 AND chat_id IS NOT NULL")?
            .exists([&history.session.id])?;
        return Ok(!is_chat);
    }
    let Some(old) = &history.replaces else {
        return Ok(true);
    };
    let newest: Option<String> = connection
        .prepare_cached("SELECT id FROM segment WHERE chat_id = ?1 ORDER BY position DESC LIMIT 1")?
        .query_row([&history.chat.id], |row| row.get(0))
        .optional()?;
    Ok(newest.as_ref() == Some(old))
}

/// The ID of each message by the agent's own ID and the role.
type MessageIDs = Vec<(String, String, String)>;

/// Deletes a segment that has messages only. Gives their IDs. `None` for any other segment, which stays.
fn take_messages_only(
    connection: &Connection,
    segment_id: &str,
) -> Result<Option<MessageIDs>, StoreError> {
    let is_messages_only = connection
        .prepare_cached("SELECT 1 FROM segment WHERE id = ?1 AND messages_only")?
        .exists([segment_id])?;
    if !is_messages_only {
        return Ok(None);
    }
    let ids = connection
        .prepare_cached(
            "SELECT message.id, message.agent_message_id, message.role FROM message
             JOIN turn ON turn.id = message.turn_id
             WHERE turn.segment_id = ?1 AND message.agent_message_id IS NOT NULL ORDER BY message.position",
        )?
        .query_map([segment_id], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)))?
        .collect::<Result<MessageIDs, rusqlite::Error>>()?;
    for delete in [
        "DELETE FROM message WHERE turn_id IN (SELECT id FROM turn WHERE segment_id = ?1)",
        "DELETE FROM turn WHERE segment_id = ?1",
        "DELETE FROM segment WHERE id = ?1",
    ] {
        connection.execute(delete, [segment_id])?;
    }
    Ok(Some(ids))
}

/// Gives the messages of the whole history the IDs that they had before, so that a search result still leads to its message.
fn keep_message_ids(
    connection: &Connection,
    segment_id: &str,
    ids: &MessageIDs,
) -> Result<(), StoreError> {
    let mut keep = connection.prepare_cached(
        "UPDATE message SET id = ?1 WHERE id = (
           SELECT message.id FROM message JOIN turn ON turn.id = message.turn_id
           WHERE turn.segment_id = ?2 AND message.agent_message_id = ?3 AND message.role = ?4
           ORDER BY message.position LIMIT 1)",
    )?;
    for (id, agent_id, role) in ids {
        keep.execute([id.as_str(), segment_id, agent_id.as_str(), role.as_str()])?;
    }
    Ok(())
}

/// How many rows of the chat's thread a segment has.
fn length(connection: &Connection, segment_id: &str) -> Result<i64, StoreError> {
    let count = connection
        .prepare_cached(
            "SELECT (SELECT COUNT(*) FROM message JOIN turn ON turn.id = message.turn_id WHERE turn.segment_id = ?1)
                  + (SELECT COUNT(*) FROM tool_call JOIN turn ON turn.id = tool_call.turn_id WHERE turn.segment_id = ?1)",
        )?
        .query_row([segment_id], |row| row.get(0))?;
    Ok(count)
}

impl Reader {
    /// Every session that the agent has listed, the one that changed last first.
    pub fn outside_sessions(&mut self, agent: Agent) -> Result<Vec<OutsideSession>, StoreError> {
        let rest = "WHERE agent = ?1 ORDER BY updated_at DESC, id";
        self.sessions(rest, agent.name())
    }

    pub fn outside_session(&mut self, id: &str) -> Result<Option<OutsideSession>, StoreError> {
        Ok(self.sessions("WHERE id = ?1", id)?.pop())
    }

    /// The session that became this chat.
    pub fn session_of_chat(&mut self, chat_id: &str) -> Result<Option<OutsideSession>, StoreError> {
        Ok(self.sessions("WHERE chat_id = ?1", chat_id)?.pop())
    }

    fn sessions(&mut self, rest: &str, value: &str) -> Result<Vec<OutsideSession>, StoreError> {
        let rows = read_rows(&self.connection, Table::OutsideSession, rest, [value])?;
        Ok(rows
            .into_iter()
            .filter_map(|row| match row {
                Row::OutsideSession(session) => Some(session),
                _ => None,
            })
            .collect())
    }

    pub fn known_sessions(&mut self, agent: Agent) -> Result<KnownSessions, StoreError> {
        let read = |sql: &str| {
            self.connection
                .prepare_cached(sql)?
                .query_map([agent.name()], |row| row.get(0))?
                .collect::<Result<BTreeSet<String>, rusqlite::Error>>()
        };
        Ok(KnownSessions {
            own: read(
                // A chat from outside that goes on in jdesk stays in its own session.
                "SELECT session_id FROM segment
                 WHERE agent = ?1 AND source = 'live' AND session_id IS NOT NULL
                   AND session_id NOT IN (SELECT session_id FROM outside_session WHERE agent = ?1 AND chat_id IS NOT NULL)",
            )?,
            deleted: read("SELECT session_id FROM deleted_session WHERE agent = ?1")?,
        })
    }

    /// The session of one of these agents that is to be read in the background next: the one that changed last of those that
    /// were not read, and of those whose messages alone were read before they changed. One that failed waits for a change.
    pub fn next_to_read(&mut self, agents: &[Agent]) -> Result<Option<OutsideSession>, StoreError> {
        let rest = format!(
            "WHERE agent IN ({}) AND NOT hidden AND updated_when_failed IS NOT updated_at
               AND (chat_id IS NULL OR updated_at > COALESCE(updated_when_read, 0) AND (
                 SELECT messages_only FROM segment WHERE chat_id = outside_session.chat_id ORDER BY position DESC LIMIT 1))
             ORDER BY updated_at DESC, id LIMIT 1",
            names(agents)
        );
        let rows = read_rows(&self.connection, Table::OutsideSession, &rest, [])?;
        Ok(rows.into_iter().find_map(|row| match row {
            Row::OutsideSession(session) => Some(session),
            _ => None,
        }))
    }

    /// How many of the sessions of these agents are chats or could not be read, and how many there are.
    pub fn count_read(&mut self, agents: &[Agent]) -> Result<(u32, u32), StoreError> {
        let counts = self.connection.query_row(
            &format!(
                "SELECT COUNT(*) FILTER (WHERE chat_id IS NOT NULL OR updated_when_failed IS updated_at), COUNT(*)
                 FROM outside_session WHERE agent IN ({}) AND NOT hidden",
                names(agents)
            ),
            [],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )?;
        Ok(counts)
    }

    /// What the chat has of one session, by the agent's own IDs.
    pub fn known_items(
        &mut self,
        chat_id: &str,
        session_id: &str,
        ids: IDs,
    ) -> Result<KnownItems, StoreError> {
        let mut known = KnownItems::default();
        let snapshot = self.connection.transaction()?;
        let mut messages = snapshot.prepare_cached(
            "SELECT message.role, message.agent_message_id,
               CASE WHEN ?3 OR (segment.source = 'live' AND message.role = 'user' AND message.subagent_id IS NULL)
                 THEN message.text ELSE '' END,
               segment.source = 'live', turn.status, segment.id, message.subagent_id IS NULL,
               CASE WHEN segment.source = 'live' AND message.role = 'user' AND message.agent_message_id IS NULL
                 THEN EXISTS (SELECT 1 FROM message AS other WHERE other.turn_id = message.turn_id AND other.id != message.id
                   AND other.role = 'user' AND other.subagent_id IS NULL) ELSE 0 END
             FROM message JOIN turn ON turn.id = message.turn_id JOIN segment ON segment.id = turn.segment_id
             WHERE message.chat_id = ?1 AND segment.session_id = ?2 AND NOT segment.hidden
             ORDER BY message.position",
        )?;
        // A message can be more than one row, and two copies of a session can both have it.
        let mut segments: BTreeMap<String, String> = BTreeMap::new();
        let mut rows = messages.query((chat_id, session_id, ids == IDs::Steps))?;
        while let Some(row) = rows.next()? {
            let role: String = row.get(0)?;
            let role: Role = serde_json::from_value(role.into()).map_err(StoreError::BadRow)?;
            let id: Option<String> = row.get(1)?;
            let text: String = row.get(2)?;
            let is_own: bool = row.get(3)?;
            let status: String = row.get(4)?;
            let is_cut = status != "ended";
            let has_other: bool = row.get(7)?;
            known.ends_cut = is_own && is_cut;
            let is_typed: bool = role == Role::User && row.get(6)?;
            if is_own && is_typed {
                known.newest_prompt = Some(text.trim().to_string());
            }
            if let Some(id) = id {
                let items = if is_own {
                    &mut known.own
                } else {
                    &mut known.read
                };
                let key = item_key(&id, role);
                let item = items.entry(key.clone()).or_default();
                if ids == IDs::Steps {
                    let segment: String = row.get(5)?;
                    let earlier = segments.insert(key, segment.clone());
                    if earlier.is_some_and(|earlier| earlier != segment) {
                        item.clear();
                    }
                    item.push_str(&text);
                }
            } else if is_own && is_typed && (is_cut || has_other) {
                known.bare_prompts.insert(text.trim().to_string());
            }
        }
        let mut calls = snapshot.prepare_cached(
            "SELECT tool_call.agent_tool_id, segment.source = 'live'
             FROM tool_call JOIN turn ON turn.id = tool_call.turn_id JOIN segment ON segment.id = turn.segment_id
             WHERE segment.chat_id = ?1 AND segment.session_id = ?2 AND NOT segment.hidden",
        )?;
        let mut rows = calls.query([chat_id, session_id])?;
        while let Some(row) = rows.next()? {
            let is_own: bool = row.get(1)?;
            let items = if is_own {
                &mut known.own
            } else {
                &mut known.read
            };
            items.insert(row.get(0)?, String::new());
        }
        Ok(known)
    }

    /// Whether jdesk has run turns of the chat in this session.
    pub fn has_own_part(&mut self, chat_id: &str, session_id: &str) -> Result<bool, StoreError> {
        let has_part = self
            .connection
            .prepare_cached(
                "SELECT 1 FROM segment WHERE chat_id = ?1 AND session_id = ?2 AND source = 'live'",
            )?
            .exists([chat_id, session_id])?;
        Ok(has_part)
    }

    /// Where the next read of a segment goes on. `session_id` is the agent's own ID of the session that is read.
    pub fn history_place(
        &mut self,
        segment_id: &str,
        session_id: &str,
    ) -> Result<HistoryPlace, StoreError> {
        let snapshot = self.connection.transaction()?;
        let next_line: Option<i64> = snapshot
            .query_row(
                "SELECT next_line FROM segment WHERE id = ?1",
                [segment_id],
                |row| row.get(0),
            )
            .optional()?;
        let turn_id: Option<String> = snapshot
            .query_row(
                "SELECT id FROM turn WHERE segment_id = ?1 ORDER BY position DESC LIMIT 1",
                [segment_id],
                |row| row.get(0),
            )
            .optional()?;
        let tool_calls = snapshot
            .prepare_cached(
                "SELECT COALESCE(subagent.agent_session_id, ?2), tool_call.agent_tool_id, tool_call.id FROM tool_call
                 LEFT JOIN subagent ON subagent.id = tool_call.subagent_id
                 WHERE tool_call.turn_id = ?1 AND tool_call.ended_at IS NULL ORDER BY tool_call.position",
            )?
            .query_map((&turn_id, session_id), |row| {
                let key = ToolKey {
                    session_id: row.get(0)?,
                    agent_tool_id: row.get(1)?,
                };
                Ok((key, row.get(2)?))
            })?
            .collect::<Result<Vec<(ToolKey, String)>, rusqlite::Error>>()?;
        let subagents = snapshot
            .prepare_cached(
                "SELECT subagent.agent_session_id, subagent.id FROM subagent
                 JOIN turn ON turn.id = subagent.turn_id
                 WHERE turn.segment_id = ?1 AND subagent.agent_session_id IS NOT NULL",
            )?
            .query_map([segment_id], |row| Ok((row.get(0)?, row.get(1)?)))?
            .collect::<Result<Vec<(String, String)>, rusqlite::Error>>()?;
        Ok(HistoryPlace {
            next_line: next_line.unwrap_or_default(),
            earlier: EarlierRows {
                turn_id,
                tool_calls,
                subagents,
            },
        })
    }
}

/// The agents' names for an `IN`.
fn names(agents: &[Agent]) -> String {
    let names: Vec<String> = agents
        .iter()
        .map(|agent| format!("'{}'", agent.name()))
        .collect();
    names.join(", ")
}

fn into_fields(value: Value) -> Map<String, Value> {
    match value {
        Value::Object(fields) => fields,
        _ => Map::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::{chat, folder, message, patch, segment, tool_call, turn};

    fn session(id: &str, chat_id: Option<&str>) -> Patch {
        let fields = json!({
            "agent": "claude",
            "session_id": format!("{id}-in-claude"),
            "folder": "/work/lists",
            "updated_at": 5,
            "chat_id": chat_id,
        });
        patch(Table::OutsideSession, id, fields)
    }

    fn read_segment(id: &str, chat_id: &str, position: i64) -> Patch {
        let mut patch = segment(id, chat_id, position);
        patch.fields.insert("source".to_string(), json!("read"));
        patch
    }

    /// A history of one turn with this many messages.
    fn writes(segment_id: &str, chat_id: &str, first: i64, count: i64) -> Vec<RecordWrite> {
        let turn_id = format!("{segment_id}-turn");
        let messages = (first..first + count).map(|position| {
            let id = format!("{segment_id}-{position}");
            let mut message = message(&id, chat_id, &turn_id, position);
            message.fields.insert("final".to_string(), json!(true));
            RecordWrite::Row(message)
        });
        let title = patch(Table::Chat, chat_id, json!({ "title": "Jars" }));
        let turn = turn(&turn_id, segment_id, 1);
        [title, turn]
            .map(RecordWrite::Row)
            .into_iter()
            .chain(messages)
            .collect()
    }

    fn add(
        folder: &DataFolder,
        database: &mut Database,
        (segment_id, position): (&str, i64),
        replaces: Option<&str>,
        (first, count): (i64, i64),
    ) -> Written {
        let contents = Arc::new(ContentStore::new(folder));
        let history = NewHistory {
            chat: chat("outside", 5),
            segment: read_segment(segment_id, "outside", position),
            session: session("s", Some("outside")),
            replaces: replaces.map(str::to_string),
        };
        let writes = writes(segment_id, "outside", first, count);
        let copy = history.build(folder, &contents, writes, 5).unwrap();
        database.add_history(&copy).unwrap()
    }

    fn hidden_segments(reader: &Reader) -> Vec<String> {
        let rest = "WHERE hidden ORDER BY position";
        read_rows(&reader.connection, Table::Segment, rest, [])
            .unwrap()
            .into_iter()
            .filter_map(|row| match row {
                Row::Segment(segment) => Some(segment.id),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn a_history_becomes_a_chat_whose_place_is_by_its_time() {
        let parent = tempfile::tempdir().unwrap();
        let folder = folder(&parent);
        let mut database = Database::open(&folder).unwrap();
        for (id, time) in [("old", 3), ("new", 9)] {
            database.write(&[chat(id, time)]).unwrap();
        }
        let written = add(&folder, &mut database, ("one", 1), None, (1, 3));
        assert_eq!(written.gone, []);
        database.check().unwrap();

        let mut reader = Reader::open(&folder).unwrap();
        let mut ids = Vec::new();
        let mut after = None;
        loop {
            let page = reader.chats(after.as_ref(), 1, None).unwrap();
            ids.extend(page.rows.into_iter().filter_map(|row| match row {
                Row::Chat(chat) => Some((chat.id, chat.title)),
                _ => None,
            }));
            let Some(next) = page.next else {
                break;
            };
            after = crate::ListPlace::from_cursor(&next);
        }
        let title = Some("Jars".to_string());
        assert_eq!(
            ids,
            [
                ("new".to_string(), None),
                ("outside".to_string(), title),
                ("old".to_string(), None)
            ]
        );
        let found = reader
            .find_text("done", 10, &crate::SearchScope::default())
            .unwrap();
        assert_eq!(found.results[0].count, 3);
        assert_eq!(fs::read_dir(folder.spool()).unwrap().count(), 0);
    }

    #[test]
    fn a_newer_copy_hides_the_old_one_unless_it_holds_less() {
        let parent = tempfile::tempdir().unwrap();
        let folder = folder(&parent);
        let mut database = Database::open(&folder).unwrap();
        add(&folder, &mut database, ("one", 1), None, (1, 3));
        let reader = Reader::open(&folder).unwrap();

        let shorter = add(&folder, &mut database, ("two", 2), Some("one"), (4, 2));
        assert_eq!(hidden_segments(&reader), Vec::<String>::new());
        assert_eq!(shorter.gone.len(), 1);
        add(&folder, &mut database, ("three", 3), Some("two"), (6, 2));
        assert_eq!(hidden_segments(&reader), ["two"]);
    }

    /// Nothing of the agent may stand between two prompts in the history then.
    #[test]
    fn each_prompt_of_a_turn_that_had_two_may_be_followed_by_nothing() {
        let parent = tempfile::tempdir().unwrap();
        let folder = folder(&parent);
        let mut database = Database::open(&folder).unwrap();
        let prompt = |id: &str, turn_id: &str, position: i64| {
            let mut row = message(id, "one", turn_id, position);
            row.fields.insert("role".to_string(), json!("user"));
            row.fields.insert("text".to_string(), json!(id));
            row
        };
        let ended = json!({ "status": "ended" });
        let rows = [
            chat("one", 5),
            segment("live", "one", 1),
            patch(Table::Segment, "live", json!({ "session_id": "s" })),
            turn("alone", "live", 1),
            turn("two", "live", 2),
            patch(Table::Turn, "alone", ended.clone()),
            patch(Table::Turn, "two", ended),
            prompt("Dig", "alone", 1),
            prompt("Sow", "two", 2),
            prompt("Water", "two", 3),
        ];
        database.write(&rows).unwrap();
        let mut reader = Reader::open(&folder).unwrap();
        let known = reader.known_items("one", "s", IDs::Steps).unwrap();
        let bare: Vec<&str> = known.bare_prompts.iter().map(String::as_str).collect();
        assert_eq!(bare, ["Sow", "Water"]);
    }

    #[test]
    fn a_deleted_chat_hides_its_session() {
        let parent = tempfile::tempdir().unwrap();
        let folder = folder(&parent);
        let mut database = Database::open(&folder).unwrap();
        add(&folder, &mut database, ("one", 1), None, (1, 3));

        let written = database.delete_chat("outside").unwrap();
        let [Row::OutsideSession(session)] = written.rows.as_slice() else {
            panic!("not one session: {:?}", written.rows);
        };
        assert_eq!((session.hidden, &session.chat_id), (true, &None));
        let page = Reader::open(&folder)
            .unwrap()
            .chats(None, 10, None)
            .unwrap();
        assert_eq!(page.rows, []);
    }

    #[test]
    fn a_later_read_starts_with_what_still_runs_in_the_last_turn() {
        let parent = tempfile::tempdir().unwrap();
        let folder = folder(&parent);
        let mut database = Database::open(&folder).unwrap();
        let ended = json!({ "ended_at": 4 });
        let rows = [
            chat("outside", 5),
            read_segment("one", "outside", 1),
            turn("first", "one", 1),
            turn("last", "one", 2),
            tool_call("left", "outside", "first", 1),
            tool_call("done", "outside", "last", 2),
            patch(Table::ToolCall, "done", ended),
            tool_call("runs", "outside", "last", 3),
            patch(Table::Segment, "one", json!({ "next_line": 7 })),
        ];
        database.write(&rows).unwrap();

        let mut reader = Reader::open(&folder).unwrap();
        let place = reader.history_place("one", "main").unwrap();
        assert_eq!(place.next_line, 7);
        assert_eq!(place.earlier.turn_id.as_deref(), Some("last"));
        let calls: Vec<(&str, &str)> = place
            .earlier
            .tool_calls
            .iter()
            .map(|(key, id)| (key.session_id.as_str(), id.as_str()))
            .collect();
        assert_eq!(calls, [("main", "runs")]);
    }
}
