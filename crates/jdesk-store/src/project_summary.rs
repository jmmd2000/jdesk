//! The summary of a project, and the chats that it is made from.

use jdesk_core::project_summary::ProjectSummary;
use jdesk_core::record::{Row, Summary};
use rusqlite::OptionalExtension;
use serde_json::json;

use crate::read::{last_ended_turn, newest_summary};
use crate::{Database, Reader, StoreError};

/// A chat of a project in which a turn has ended.
#[derive(Debug, Clone, PartialEq)]
pub struct ProjectChat {
    pub id: String,
    /// `None` until the chat has a title.
    pub title: Option<String>,
    pub summary: Option<Summary>,
    /// A turn has ended since the summary, or there is none.
    pub has_new_turn: bool,
}

impl Database {
    /// Puts the summary in place of the project's old one. Gives false, and saves nothing, when a chat that it was made
    /// from is gone.
    pub fn save_project_summary(&mut self, summary: &ProjectSummary) -> Result<bool, StoreError> {
        let transaction = self.connection.transaction()?;
        for chat in &summary.chats {
            let is_there: bool = transaction.query_row(
                "SELECT EXISTS (SELECT 1 FROM chat WHERE id = ?1)",
                [&chat.chat_id],
                |row| row.get(0),
            )?;
            if !is_there {
                return Ok(false);
            }
        }
        transaction.execute(
            "DELETE FROM project_summary WHERE project_id = ?1",
            [&summary.project_id],
        )?;
        transaction.execute(
            "INSERT INTO project_summary (id, project_id, done, chats, agent, model, written_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            (
                &summary.id,
                &summary.project_id,
                &summary.done,
                json!(summary.chats).to_string(),
                summary.agent.name(),
                &summary.model,
                summary.written_at,
            ),
        )?;
        transaction.commit()?;
        Ok(true)
    }
}

impl Reader {
    /// The summary with this ID, or of the project with it.
    pub fn project_summary(&self, id: &str) -> Result<Option<ProjectSummary>, StoreError> {
        let read = |row: &rusqlite::Row<'_>| {
            let chats: String = row.get("chats")?;
            let fields = json!({
                "id": row.get::<_, String>("id")?,
                "project_id": row.get::<_, String>("project_id")?,
                "done": row.get::<_, String>("done")?,
                "agent": row.get::<_, String>("agent")?,
                "model": row.get::<_, Option<String>>("model")?,
                "written_at": row.get::<_, i64>("written_at")?,
            });
            Ok((fields, chats))
        };
        let query = "SELECT * FROM project_summary WHERE id = ?1 OR project_id = ?1";
        let found = self.connection.query_row(query, [id], read).optional()?;
        let Some((mut fields, chats)) = found else {
            return Ok(None);
        };
        fields["chats"] = serde_json::from_str(&chats).map_err(StoreError::BadRow)?;
        serde_json::from_value(fields)
            .map(Some)
            .map_err(StoreError::BadRow)
    }

    /// The chats of a project in which a turn has ended, the latest activity first. A chat that a turn of another one
    /// started is left out, because its work is in the other one.
    pub fn project_chats(&mut self, project_id: &str) -> Result<Vec<ProjectChat>, StoreError> {
        let snapshot = self.connection.transaction()?;
        let mut statement = snapshot.prepare_cached(
            "SELECT id, coalesce(nullif(title_by_user, ''), title) FROM chat
             WHERE project_id = ?1 AND parent_chat_id IS NULL ORDER BY last_activity_at DESC, id",
        )?;
        let ids = statement
            .query_map([project_id], |row| Ok((row.get(0)?, row.get(1)?)))?
            .collect::<Result<Vec<(String, Option<String>)>, rusqlite::Error>>()?;
        let mut chats = Vec::new();
        for (id, title) in ids {
            let Some(turn_id) = last_ended_turn(&snapshot, &id)? else {
                continue;
            };
            let summary = match newest_summary(&snapshot, &id)?.pop() {
                Some(Row::Summary(summary)) => Some(summary),
                _ => None,
            };
            let read_to = summary
                .as_ref()
                .and_then(|summary| summary.last_turn_id.as_ref());
            chats.push(ProjectChat {
                has_new_turn: read_to != Some(&turn_id),
                id,
                title,
                summary,
            });
        }
        Ok(chats)
    }
}
