//! What each agent offered before its first chat.

use jdesk_core::options::{ChosenOptions, Offer};
use jdesk_core::record::Agent;
use rusqlite::OptionalExtension;
use serde_json::json;

use crate::{Database, Reader, StoreError};

impl Database {
    /// Keeps what an agent offers. It replaces what was kept before.
    pub fn save_offer(&self, agent: Agent, offer: &Offer, at: i64) -> Result<(), StoreError> {
        self.connection.execute(
            "INSERT OR REPLACE INTO offer (agent, options, commands, model, effort, seen_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            (
                agent.name(),
                json!(offer.options).to_string(),
                json!(offer.commands).to_string(),
                &offer.chosen.model,
                &offer.chosen.effort,
                at,
            ),
        )?;
        Ok(())
    }
}

impl Reader {
    /// `None` for an agent that has not been asked.
    pub fn offer(&self, agent: Agent) -> Result<Option<Offer>, StoreError> {
        type Columns = (String, String, Option<String>, Option<String>);
        let found: Option<Columns> = self
            .connection
            .query_row(
                "SELECT options, commands, model, effort FROM offer WHERE agent = ?1",
                [agent.name()],
                |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?)),
            )
            .optional()?;
        let Some((options, commands, model, effort)) = found else {
            return Ok(None);
        };
        Ok(Some(Offer {
            options: serde_json::from_str(&options).map_err(StoreError::BadRow)?,
            commands: serde_json::from_str(&commands).map_err(StoreError::BadRow)?,
            chosen: ChosenOptions {
                model,
                effort,
                mode: None,
            },
        }))
    }
}
