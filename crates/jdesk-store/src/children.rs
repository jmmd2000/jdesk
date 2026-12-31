//! The chats that a chat started as subagents in other agents.

use jdesk_core::record::{Row, Table};
use jdesk_core::subagent_tools::{Answer, ChildNews};
use rusqlite::{Connection, OptionalExtension};

use crate::tables::read_rows;
use crate::{Reader, StoreError};

impl Reader {
    /// The ID of the turn that the chat has open.
    pub fn open_turn(&self, chat_id: &str) -> Result<Option<String>, StoreError> {
        let id = self
            .connection
            .query_row(
                "SELECT turn.id FROM turn JOIN segment ON segment.id = turn.segment_id
                 WHERE segment.chat_id = ?1 AND turn.status = 'running'
                 ORDER BY segment.position DESC, turn.position DESC LIMIT 1",
                [chat_id],
                |row| row.get(0),
            )
            .optional()?;
        Ok(id)
    }

    /// The IDs of the chats that a turn started.
    pub fn children_of_turn(&self, turn_id: &str) -> Result<Vec<String>, StoreError> {
        let ids = self
            .connection
            .prepare("SELECT id FROM chat WHERE parent_turn_id = ?1 ORDER BY rowid")?
            .query_map([turn_id], |row| row.get(0))?
            .collect::<Result<Vec<String>, rusqlite::Error>>()?;
        Ok(ids)
    }

    /// How a chat that `parent_id` started is getting on. `None` for any other chat.
    pub fn child_news(
        &mut self,
        parent_id: &str,
        child_id: &str,
    ) -> Result<Option<ChildNews>, StoreError> {
        let snapshot = self.connection.transaction()?;
        let row = read_rows(
            &snapshot,
            Table::Chat,
            "WHERE id = ?1 AND parent_chat_id = ?2",
            [child_id, parent_id],
        )?
        .pop();
        let Some(Row::Chat(chat)) = row else {
            return Ok(None);
        };
        let (Some(origin), Some(agent)) = (chat.child, chat.agent) else {
            return Ok(None);
        };
        let turn = read_rows(
            &snapshot,
            Table::Turn,
            "WHERE id = (SELECT turn.id FROM turn JOIN segment ON segment.id = turn.segment_id
                         WHERE segment.chat_id = ?1 ORDER BY segment.position, turn.position LIMIT 1)",
            [child_id],
        )?
        .pop();
        let turn = match turn {
            Some(Row::Turn(turn)) => Some(turn),
            _ => None,
        };
        let answer = match &turn {
            Some(turn) => last_reply(&snapshot, &turn.id)?,
            None => None,
        };
        Ok(Some(ChildNews {
            id: chat.id,
            agent,
            title: chat.title_by_user.or(chat.title).unwrap_or_default(),
            status: origin.status,
            state: chat.state,
            queue_held_reason: chat.queue_held_reason,
            error: turn
                .as_ref()
                .and_then(|turn| turn.error.clone())
                .or(chat.last_error),
            stop_reason: turn.and_then(|turn| turn.stop_reason),
            answer,
        }))
    }
}

/// What the chat's own agent said last in the turn.
fn last_reply(connection: &Connection, turn_id: &str) -> Result<Option<Answer>, StoreError> {
    let row = read_rows(
        connection,
        Table::Message,
        "WHERE turn_id = ?1 AND role = 'agent' AND subagent_id IS NULL ORDER BY position DESC LIMIT 1",
        [turn_id],
    )?
    .pop();
    Ok(match row {
        Some(Row::Message(message)) => Some(Answer {
            text: message.text,
            is_cut: message.text_bytes.is_some(),
        }),
        _ => None,
    })
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use jdesk_core::record::TurnStatus;
    use serde_json::json;

    use super::*;
    use crate::testing::{chat, folder, message, patch, queued_prompt, segment, turn};
    use crate::{ContentStore, Database, RecordWriter};

    #[test]
    fn a_child_that_never_got_to_its_turn_says_why() {
        let parent = tempfile::tempdir().unwrap();
        let folder = folder(&parent);
        let mut database = Database::open(&folder).unwrap();
        let started_by = json!({ "parent_chat_id": "one", "parent_turn_id": "t" });
        let waits = json!({ "queue_held": true, "queue_held_reason": "no_place" });
        database
            .write(&[
                chat("one", 1),
                segment("s", "one", 1),
                turn("t", "s", 1),
                chat("child", 2),
                patch(Table::Chat, "child", started_by),
                patch(Table::Chat, "child", waits),
                segment("cs", "child", 1),
                queued_prompt("asked", "child", 1),
            ])
            .unwrap();
        let mut reader = Reader::open(&folder).unwrap();
        let mut status = || {
            let news = reader.child_news("one", "child").unwrap();
            news.unwrap().status
        };
        assert_eq!(status(), TurnStatus::Running);

        let set = |fields| [patch(Table::Chat, "child", fields)];
        let cancelled = json!({ "queue_held_reason": "cancelled" });
        database.write(&set(cancelled)).unwrap();
        assert_eq!(status(), TurnStatus::Cancelled);

        let waits = json!({ "queue_held_reason": "no_place" });
        database.write(&set(waits)).unwrap();
        let contents = Arc::new(ContentStore::new(&folder));
        let mut writer = RecordWriter::new(contents);
        writer.cut_short_all(&mut database, 9).unwrap();
        assert_eq!(status(), TurnStatus::CutShort);

        database
            .write(&set(json!({ "last_error": "It is not there." })))
            .unwrap();
        assert_eq!(status(), TurnStatus::Failed);
    }

    #[test]
    fn the_answer_is_the_last_reply_of_the_first_turn_and_only_for_its_parent() {
        let parent = tempfile::tempdir().unwrap();
        let folder = folder(&parent);
        let mut database = Database::open(&folder).unwrap();
        let started_by = json!({ "parent_chat_id": "one", "parent_turn_id": "t" });
        let says = |id: &str, turn_id: &str, position: i64| {
            let mut said = message(id, "child", turn_id, position);
            said.fields.insert("text".to_string(), json!(id));
            said
        };
        database
            .write(&[
                chat("one", 1),
                chat("two", 1),
                segment("s", "one", 1),
                turn("t", "s", 1),
                chat("child", 2),
                patch(Table::Chat, "child", started_by),
                segment("cs", "child", 1),
                turn("first", "cs", 1),
                patch(Table::Turn, "first", json!({ "status": "ended" })),
                turn("second", "cs", 2),
                says("I start.", "first", 1),
                says("Forty jars.", "first", 2),
                says("You are welcome.", "second", 3),
            ])
            .unwrap();
        let mut reader = Reader::open(&folder).unwrap();
        let news = reader.child_news("one", "child").unwrap().unwrap();
        assert_eq!(news.answer.unwrap().text, "Forty jars.");
        assert_eq!(reader.child_news("two", "child").unwrap(), None);
        assert_eq!(reader.children_of_turn("t").unwrap(), ["child"]);
        assert_eq!(reader.open_turn("one").unwrap().as_deref(), Some("t"));
    }
}
