use std::io;
use std::path::{Path, PathBuf};

/// Everything that can go wrong in the store.
#[derive(Debug, thiserror::Error)]
pub enum StoreError {
    /// Another read has brought the session in, or a newer copy of it.
    #[error("the session has been read by another in the meantime")]
    ReadAlready,

    #[error(
        "the data folder {0} has no tier: its name must be jdesk or end in _dev, _test or _test_e2e"
    )]
    UnknownTier(PathBuf),

    #[error(
        "refusing to wipe {0}: only a folder whose name ends in _dev, _test or _test_e2e can be wiped"
    )]
    WipeRefused(PathBuf),

    #[error(
        "the database is at schema {found}, and this jdesk knows up to {known}. Install a newer jdesk"
    )]
    NewerDatabase { found: usize, known: usize },

    #[error("the database failed its check: {0}")]
    CheckFailed(String),

    #[error("a write must touch between 1 and 200 rows, and this one touches {0}")]
    WriteSize(usize),

    #[error("the {table} table has no field {field:?} that takes this value")]
    BadField { table: &'static str, field: String },

    #[error("a row does not fit its type: {0}")]
    BadRow(#[source] serde_json::Error),

    #[error("a row names the content file {0}, which the store does not have")]
    ContentMissing(String),

    #[error("the prompt {0} is not in the queue")]
    PromptMissing(String),

    #[error("line {line} of the trace {path} can't be read: {source}")]
    BadTrace {
        path: PathBuf,
        line: usize,
        #[source]
        source: serde_json::Error,
    },

    #[error(
        "the trace of the chat {0} is not whole, or a part of the chat came from outside, so it can't be rebuilt"
    )]
    TraceNotWhole(String),

    #[error("it was asked to stop")]
    Stopped,

    #[error("database: {0}")]
    Database(#[from] rusqlite::Error),

    #[error("could not {action} {path}: {source}")]
    Io {
        action: &'static str,
        path: PathBuf,
        #[source]
        source: io::Error,
    },
}

impl StoreError {
    /// Builds the `Io` error for a failed file operation, for use with `map_err`.
    pub(crate) fn io(action: &'static str, path: &Path) -> impl FnOnce(io::Error) -> StoreError {
        let path = path.to_path_buf();
        move |source| StoreError::Io {
            action,
            path,
            source,
        }
    }
}
