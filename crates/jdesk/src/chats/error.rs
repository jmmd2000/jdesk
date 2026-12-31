use std::path::PathBuf;

use jdesk_core::attachment::BadFile;
use jdesk_core::chat::Refused;
use jdesk_core::options::OptionKind;
use jdesk_core::record::Agent;
use jdesk_store::StoreError;

use crate::acp::AgentError;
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
    #[error("the folder would make the agent run something that has not been allowed")]
    FolderNotTrusted,
    #[error("the folder has another list by now")]
    FolderChanged,
    #[error("{limit} chats are working, and no more can be awake at once")]
    LiveLimit { limit: usize },
    #[error("too little memory is free to start another agent")]
    LowMemory,
    #[error("the helper is stopping")]
    Stopping,
    #[error("the chat has work to do. Wait for it or cancel it, then try again")]
    Working,
    #[error("the chat is archived. Restore it, then try again")]
    Archived,
    #[error("the chat is open in another program, or nothing could tell whether it is")]
    OpenElsewhere,
    #[error("the other program did not close")]
    NotClosed,
    #[error("the chat did not start outside jdesk, or has left the session it started in")]
    Own,
    #[error("the agent no longer has the session")]
    SessionGone,
    #[error(transparent)]
    Agent(#[from] AgentError),
    #[error("the text of the handover is another one by now")]
    PreviewChanged,
    #[error("there is no such summary")]
    UnknownSummary,
    #[error("summaries are off in the settings")]
    SummariesOff,
    #[error("nothing was said in the chat yet")]
    NothingSaid,
    #[error("the chat \"{title}\" was not summed up: {reason}")]
    ChatNotSummedUp { title: String, reason: String },
    #[error("the model wrote nothing")]
    NoSummary,
    #[error("the prompt has no text and no attachment")]
    EmptyPrompt,
    #[error("the ID of a prompt must be a UUID in lower case")]
    BadPromptID,
    #[error("another chat has a prompt with this ID")]
    PromptIDTaken,
    #[error("a prompt can have {0} attachments")]
    TooManyAttachments(usize),
    #[error("the attachment {0:?} is not in the store")]
    ContentMissing(String),
    #[error("the attachment {name:?} {reason}")]
    BadAttachment { name: String, reason: BadFile },
    #[error("the agent offers no {option} {value:?}", option = .option.name())]
    NotOffered { option: OptionKind, value: String },
    #[error("the agent did not take the {option}: {reason}", option = .option.name())]
    OptionRefused { option: OptionKind, reason: String },
    #[error("{0}")]
    AgentFailed(String),
    #[error("the approval has no option {0:?}")]
    UnknownOption(String),
    #[error(transparent)]
    Refused(#[from] Refused),
    #[error(transparent)]
    Helper(#[from] HelperError),
}

impl ChatError {
    /// Whether another read of the same session was faster.
    pub fn is_read_already(&self) -> bool {
        matches!(
            self,
            ChatError::Helper(HelperError::Store(StoreError::ReadAlready))
        )
    }
}
