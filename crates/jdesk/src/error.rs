use std::io;
use std::path::{Path, PathBuf};

use jdesk_store::StoreError;

use crate::config::ConfigError;

/// Everything that can stop the helper.
#[derive(Debug, thiserror::Error)]
pub enum HelperError {
    #[error(transparent)]
    Config(#[from] ConfigError),

    #[error(transparent)]
    Store(#[from] StoreError),

    #[error("another jdesk is already running on {0}")]
    AlreadyRunning(PathBuf),

    #[error("could not {action} {path}: {source}")]
    Io {
        action: &'static str,
        path: PathBuf,
        #[source]
        source: io::Error,
    },

    #[error("no jdesk is running on {0}")]
    NotRunning(PathBuf),

    #[error("the helper and this command disagree about a message: {0}")]
    Protocol(#[source] serde_json::Error),

    #[error("the helper could not answer: {0}")]
    Refused(String),

    #[error("`{command}` failed: {reason}")]
    Command { command: String, reason: String },

    #[error("{path:?} can't be the backup folder: {reason}")]
    BackupFolder { path: String, reason: String },

    #[error(
        "the helper did not answer within {seconds} seconds. Its messages: journalctl --user -u jdesk.service -n 50\n{way_back}"
    )]
    DidNotStart { seconds: u64, way_back: String },

    #[error("make install has left no record on this PC, so there is nothing to undo")]
    NotInstalled,

    #[error("could not start the runtime: {0}")]
    Runtime(#[source] io::Error),
}

impl HelperError {
    /// Builds the `Io` error for a failed file operation, for use with `map_err`.
    pub fn io(action: &'static str, path: &Path) -> impl FnOnce(io::Error) -> HelperError {
        let path = path.to_path_buf();
        move |source| HelperError::Io {
            action,
            path,
            source,
        }
    }
}
