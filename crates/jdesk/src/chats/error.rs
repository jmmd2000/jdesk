use std::path::PathBuf;

use jdesk_core::chat::Refused;
use jdesk_core::options::OptionKind;
use jdesk_core::record::Agent;

use crate::error::HelperError;

/// Why a chat did not do what was asked. Nothing was saved.
#[derive(Debug, thiserror::Error)]
pub enum ChatError {
    #[error("there is no such chat")]
    UnknownChat,
    #[error("there is no such request")]
    UnknownRequest,
    #[error("{0:?} is not available")]
    AgentUnavailable(Agent),
    #[error("there is no folder {0}")]
    FolderMissing(PathBuf),
    #[error("{limit} chats are working, and no more can be awake at once")]
    LiveLimit { limit: usize },
    #[error("too little memory is free to start another agent")]
    LowMemory,
    #[error("the prompt has no text")]
    EmptyPrompt,
    #[error("the agent offers no {option} {value:?}", option = .option.name())]
    NotOffered { option: OptionKind, value: String },
    #[error("the agent did not take the {option}: {reason}", option = .option.name())]
    OptionRefused { option: OptionKind, reason: String },
    #[error("the approval has no option {0:?}")]
    UnknownOption(String),
    #[error(transparent)]
    Refused(#[from] Refused),
    #[error(transparent)]
    Helper(#[from] HelperError),
}
