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

    /// It has no reason, because the parser's own text can quote the file, which holds tokens.
    #[error("the list of MCP servers in {0} can't be understood")]
    BadServerList(PathBuf),

    #[error("the helper and this command disagree about a message: {0}")]
    Protocol(#[source] serde_json::Error),

    #[error("the helper could not answer: {0}")]
    Refused(String),

    #[error("`{command}` failed: {reason}")]
    Command { command: String, reason: String },

    #[error("`{0}` gave no answer")]
    NoAnswer(String),

    #[error("the backup folder {0} isn't there. Is its drive gone?")]
    NoBackupFolder(PathBuf),

    #[error("{path:?} can't be the backup folder: {reason}")]
    BackupFolder { path: String, reason: String },

    #[error("there is no built interface in {0}. Run `pnpm build` first")]
    NoInterface(PathBuf),

    #[error("there are no adapters in {0}. Run `pnpm build:adapters` first")]
    NoAdapters(PathBuf),

    #[error(
        "the helper did not answer within {seconds} seconds. Its messages: journalctl --user -u jdesk.service -n 50\n{way_back}"
    )]
    DidNotStart { seconds: u64, way_back: String },

    #[error(
        "an install would cut short the chats that are working, {0} in all. Wait for them or cancel them, then run it again. See them with: JDESK_INSTANCE=daily jdesk status"
    )]
    ChatsWorking(usize),

    #[error("no install has left a record on this PC, so there is nothing to undo")]
    NotInstalled,

    #[error(
        "could not listen on port {port} of 127.0.0.1: {source}. Another program may be using it"
    )]
    Listen {
        port: u16,
        #[source]
        source: io::Error,
    },

    #[error("could not watch the artefacts: {0}")]
    Watch(#[source] notify::Error),

    #[error(
        "systemd doesn't run for your user in WSL, so jdesk can't start. Run `wsl --shutdown` in PowerShell, which ends everything in WSL, then open WSL again"
    )]
    NoUserSystemd,

    #[error("the login shell did not answer")]
    NoLoginShell,

    #[error("the thread that writes to the database has stopped")]
    WriterStopped,

    #[error("the helper no longer listens on one of its ports")]
    PortClosed,

    #[error("a background task failed: {0}")]
    Task(#[source] tokio::task::JoinError),

    #[error("the system gave no random numbers: {0}")]
    Random(#[source] getrandom::Error),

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
