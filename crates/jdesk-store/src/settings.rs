//! What the user has chosen for every window.

use jdesk_core::settings::Settings;
use rusqlite::OptionalExtension;
use serde_json::json;

use crate::{Database, Reader, StoreError};

impl Database {
    pub fn save_settings(&self, settings: &Settings) -> Result<(), StoreError> {
        self.connection.execute(
            "INSERT OR REPLACE INTO settings (id, settings) VALUES (1, ?1)",
            [json!(settings).to_string()],
        )?;
        Ok(())
    }
}

impl Reader {
    pub fn settings(&self) -> Result<Settings, StoreError> {
        let text: Option<String> = self
            .connection
            .query_row("SELECT settings FROM settings", [], |row| row.get(0))
            .optional()?;
        match text {
            Some(text) => serde_json::from_str(&text).map_err(StoreError::BadRow),
            None => Ok(Settings::default()),
        }
    }
}
