//! What each agent last offered.

use jdesk_core::options::{ChosenOptions, Offer};
use jdesk_core::record::Agent;
use rusqlite::OptionalExtension;
use serde_json::json;

use crate::{Database, Reader, StoreError};

impl Database {
    /// An ordinary session supplies its options. An empty model list leaves a saved offer with models in place.
    /// A check also supplies the commands and resets the age.
    pub fn save_offer(
        &self,
        agent: Agent,
        offer: &Offer,
        is_check: bool,
        at: i64,
    ) -> Result<bool, StoreError> {
        let changed = self.connection.execute(
            "INSERT INTO offer (agent, options, commands, model, effort, seen_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)
             ON CONFLICT (agent) DO UPDATE SET
               options = excluded.options, commands = CASE WHEN ?7 THEN excluded.commands ELSE offer.commands END,
               model = excluded.model, effort = excluded.effort, seen_at = excluded.seen_at
             WHERE (?8 OR coalesce(json_array_length(offer.options, '$.models'), 0) = 0)
               AND (offer.options != excluded.options
                 OR (?7 AND (offer.commands != excluded.commands OR offer.model IS NOT excluded.model
                   OR offer.effort IS NOT excluded.effort)))",
            (
                agent.name(),
                json!(offer.options).to_string(),
                json!(offer.commands).to_string(),
                &offer.chosen.model,
                &offer.chosen.effort,
                at,
                is_check,
                !offer.options.models.is_empty(),
            ),
        )? > 0;
        if is_check && !changed {
            self.connection.execute(
                "UPDATE offer SET seen_at = ?2 WHERE agent = ?1 AND seen_at != ?2",
                (agent.name(), at),
            )?;
        }
        Ok(changed)
    }
}

impl Reader {
    pub fn offer_seen_at(&self, agent: Agent) -> Result<Option<i64>, StoreError> {
        Ok(self
            .connection
            .query_row(
                "SELECT seen_at FROM offer WHERE agent = ?1",
                [agent.name()],
                |row| row.get(0),
            )
            .optional()?)
    }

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
