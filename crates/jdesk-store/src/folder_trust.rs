//! What the user has allowed each folder to make an agent run.

use jdesk_core::record::Agent;
use rusqlite::OptionalExtension;

use crate::{Database, Reader, StoreError};

impl Database {
    /// Allows the list that `listed` is the hash of. It replaces what was allowed before.
    pub fn trust_folder(
        &self,
        folder: &str,
        agent: Agent,
        listed: &str,
        at: i64,
    ) -> Result<(), StoreError> {
        self.connection.execute(
            "INSERT INTO folder_trust (folder, agent, listed, trusted_at) VALUES (?1, ?2, ?3, ?4)
             ON CONFLICT (folder, agent) DO UPDATE SET listed = excluded.listed, trusted_at = excluded.trusted_at",
            (folder, agent.name(), listed, at),
        )?;
        Ok(())
    }
}

impl Reader {
    /// The hash of the list that was allowed. `None` for a folder that was never trusted with this agent.
    pub fn trusted_list(&self, folder: &str, agent: Agent) -> Result<Option<String>, StoreError> {
        let listed = self
            .connection
            .query_row(
                "SELECT listed FROM folder_trust WHERE folder = ?1 AND agent = ?2",
                [folder, agent.name()],
                |row| row.get(0),
            )
            .optional()?;
        Ok(listed)
    }
}
