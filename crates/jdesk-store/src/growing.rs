//! The text of a message that is still being written.

use std::fs::{File, OpenOptions};
use std::io::Write;
use std::os::unix::fs::OpenOptionsExt;
use std::path::PathBuf;

use serde_json::{Map, Value, json};

use crate::content::{LARGEST_MESSAGE, preview};
use crate::{ContentStore, Database, StoreError};

/// Holds the whole text while it fits in the row. A longer text goes to a spool file, and only its start stays here.
#[derive(Debug, Default)]
pub(crate) struct GrowingText {
    text: String,
    bytes: usize,
    /// The length of the whole text in UTF-16 units.
    units: usize,
    spool: Option<(PathBuf, File)>,
    /// True when the row does not have the newest text yet.
    pub(crate) unsaved: bool,
}

impl GrowingText {
    /// Adds the piece and gives its place in the whole text, in UTF-16 units.
    pub(crate) fn append(
        &mut self,
        contents: &ContentStore,
        message_id: &str,
        piece: &str,
    ) -> Result<usize, StoreError> {
        let offset = self.units;
        self.units += piece.encode_utf16().count();
        self.keep(contents, message_id, piece)?;
        Ok(offset)
    }

    fn keep(
        &mut self,
        contents: &ContentStore,
        message_id: &str,
        piece: &str,
    ) -> Result<(), StoreError> {
        self.unsaved = true;
        self.bytes += piece.len();
        if self.spool.is_none() {
            self.text.push_str(piece);
            if self.bytes <= LARGEST_MESSAGE {
                return Ok(());
            }
            let path = contents.spool_file(message_id);
            let file = OpenOptions::new()
                .create(true)
                .truncate(true)
                .write(true)
                .mode(0o600)
                .open(&path)
                .map_err(StoreError::io("create", &path))?;
            let whole = std::mem::take(&mut self.text);
            self.text = preview(&whole).to_string();
            self.spool = Some((path, file));
            return self.write_to_spool(&whole);
        }
        self.write_to_spool(piece)
    }

    fn write_to_spool(&mut self, piece: &str) -> Result<(), StoreError> {
        let Some((path, file)) = &mut self.spool else {
            return Ok(());
        };
        file.write_all(piece.as_bytes())
            .map_err(StoreError::io("write", path))
    }

    /// What the message's row holds while the text grows.
    pub(crate) fn fields(&self) -> Map<String, Value> {
        let mut fields = Map::from_iter([("text".to_string(), json!(self.text))]);
        if self.spool.is_some() {
            fields.insert("text_bytes".to_string(), json!(self.bytes));
        }
        fields
    }

    /// What the message's row holds once the text is complete.
    pub(crate) fn finish(
        self,
        contents: &ContentStore,
        database: &Database,
        at: i64,
    ) -> Result<Map<String, Value>, StoreError> {
        let mut fields = self.fields();
        if let Some((path, file)) = self.spool {
            drop(file);
            let hash = contents.adopt(database, &path, at)?;
            fields.insert("content_hash".to_string(), json!(hash));
        }
        fields.insert("final".to_string(), json!(true));
        Ok(fields)
    }
}

/// What a message's row holds for a text that is complete from the start.
pub(crate) fn whole_text_fields(
    text: &str,
    contents: &ContentStore,
    database: &Database,
    at: i64,
) -> Result<Map<String, Value>, StoreError> {
    if text.len() <= LARGEST_MESSAGE {
        return Ok(Map::from_iter([("text".to_string(), json!(text))]));
    }
    let hash = contents.save(database, text.as_bytes(), at)?;
    Ok(Map::from_iter([
        ("text".to_string(), json!(preview(text))),
        ("text_bytes".to_string(), json!(text.len())),
        ("content_hash".to_string(), json!(hash)),
    ]))
}
