//! What a line from an agent, or a step of the chat, changes in the record.
//!
//! A `Change` speaks the agent's language: it names a tool call by the agent's own ID and knows no row.
//! The recorder turns changes into `RecordWrite`s, which name rows.

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};

use crate::agent::Account;
use crate::line::LinePlace;
use crate::mcp_use::ServerCall;
use crate::options::{ChosenOptions, SessionOptions, SlashCommand};
use crate::quota::MeterNews;
use crate::record::{CancelStep, Patch, Role, Table, TurnKind, TurnStatus};
use crate::standing_question::StandingQuestion;

/// The changes that one step makes to the record, with what they have in common.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Write {
    /// The turn the changes belong to. `None` for changes that arrive with no turn open.
    pub turn_id: Option<String>,
    /// The line the changes came from. `None` when they came from the helper.
    pub line: Option<LinePlace>,
    /// When it happened, in UTC milliseconds.
    pub at: i64,
    pub changes: Vec<Change>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub enum Change {
    Message(MessagePiece),
    ToolCall(ToolCallChange),
    Subagent(SubagentChange),
    /// The agent's plan entries, which replace the ones before.
    Plan(Value),
    /// The session's slash commands, which replace the ones before.
    Commands(Vec<SlashCommand>),
    /// The session's models, effort levels and modes, which replace the ones before.
    Options(SessionOptions),
    /// What is chosen in the session now. An option that is `None` keeps its value.
    Chosen(ChosenOptions),
    /// The agent's title for the chat.
    Title(Option<String>),
    Usage(UsageChange),
    /// The newest figures of the agent's plan.
    Quota(Vec<MeterNews>),
    /// The account that the agent uses now.
    Account(Account),
    TurnExtra(Map<String, Value>),
    SegmentExtra(Map<String, Value>),
    /// An update of a kind that is not known here, or one that lacks the field that says what it is about.
    Unknown {
        kind: String,
        fields: Map<String, Value>,
    },

    /// The text that goes to a new session before its first prompt. The turn that sends it opens next.
    Handover(String),
    TurnOpened(TurnKind),
    /// A turn that ran in a session from outside jdesk. Its prompt, if it has one, comes as a message.
    PastTurnOpened(TurnKind),
    TurnClosed(TurnClose),
    TurnStalled(bool),
    TurnSlept,
    ToolCallLongRunning(ToolKey),
    /// The call still ran when its turn was cancelled.
    ToolCallCancelled(ToolKey),
    RequestOpened(Box<NewRequest>),
    /// The agent asks something that has no request. See `standing_question`.
    QuestionStands(StandingQuestion),
    RequestAnswered {
        row_id: String,
        kind: RequestKind,
        answer: Answer,
    },
    PromptRemoved {
        prompt_id: String,
    },
    /// Whether the agent has a waiting prompt for the turn that runs.
    PromptGoesIn {
        prompt_id: String,
        goes_in: bool,
    },
    /// The agent has taken the prompt into the turn, so it leaves the queue and stands in the thread.
    PromptWentIn {
        prompt_id: String,
    },
    LastError(Option<String>),
    /// Marks every row of the chat that is still running as cut short.
    CutShort,
}

/// A piece of a message or a thought. Pieces that follow each other make one row.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct MessagePiece {
    pub session_id: String,
    pub role: Role,
    pub agent_message_id: Option<String>,
    pub text: String,
    pub image: Option<Image>,
    /// Content that is neither text nor an image, as sent.
    pub other_content: Option<Value>,
    pub extra: Map<String, Value>,
}

/// An image as an agent sends it.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Image {
    pub base64: String,
}

/// A new tool call, or news of one. A field that is `None` was not in the line, and keeps its value.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct ToolCallChange {
    pub session_id: String,
    pub agent_tool_id: String,
    /// True for the line that starts the call, false for an update to it.
    pub starts_call: bool,
    pub kind: Option<String>,
    pub title: Option<String>,
    pub status: Option<String>,
    pub locations: Option<Vec<String>>,
    pub input: Option<String>,
    /// The command that the input names, for a tool that runs one.
    pub command: Option<String>,
    pub output: Option<String>,
    pub output_piece: Option<String>,
    pub diffs: Option<Vec<WholeDiff>>,
    pub images: Vec<Image>,
    pub extra: Map<String, Value>,
}

/// What tells one tool call from another. An agent's own ID for a call is only its own within one session.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize)]
pub struct ToolKey {
    pub session_id: String,
    pub agent_tool_id: String,
}

impl ToolCallChange {
    pub fn key(&self) -> ToolKey {
        ToolKey {
            session_id: self.session_id.clone(),
            agent_tool_id: self.agent_tool_id.clone(),
        }
    }

    /// Whether the call runs after this change. `None` when the change does not say.
    ///
    /// A status that ACP does not list counts as an end, so that a new word for "stopped" can't leave a call running
    /// for good. The next update with a known status puts it right.
    pub fn is_running(&self) -> Option<bool> {
        match self.status.as_deref() {
            Some("pending" | "in_progress") => Some(true),
            Some(_) => Some(false),
            None if self.starts_call => Some(true),
            None => None,
        }
    }
}

/// The text before and after a change, of a file or of a part of it. A new file has no old text, and a deleted one no
/// new text.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct WholeDiff {
    pub path: String,
    /// The number of the first line of `new_text` in the file. `None` when the agent does not say.
    pub first_line: Option<i64>,
    pub old_text: Option<String>,
    pub new_text: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct SubagentChange {
    /// The subagent's own session. Its messages and tool calls arrive under this ID.
    pub agent_session_id: String,
    /// The agent's own ID for the call that started the subagent.
    pub agent_tool_id: Option<String>,
    pub title: Option<String>,
    pub kind: Option<String>,
    pub state: Option<String>,
    pub stop_reason: Option<String>,
    pub extra: Map<String, Value>,
}

impl SubagentChange {
    /// A subagent whose state is not given has just been announced.
    pub fn is_running(&self) -> bool {
        matches!(self.state.as_deref(), Some("running") | None)
    }
}

#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct UsageChange {
    pub session_id: String,
    pub context_used: Option<i64>,
    pub context_size: Option<i64>,
    pub tokens: Option<Value>,
    pub cost: Option<f64>,
    pub extra: Map<String, Value>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct TurnClose {
    pub status: TurnStatus,
    pub stop_reason: Option<String>,
    pub error: Option<String>,
    pub cancel_step: Option<CancelStep>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub enum RequestKind {
    Approval,
    Question,
}

impl RequestKind {
    pub fn table(self) -> Table {
        match self {
            RequestKind::Approval => Table::Approval,
            RequestKind::Question => Table::Question,
        }
    }
}

/// The field in an approval's `extra` that says who allowed it, when that was not the user.
pub const ALLOWED_BY: &str = "allowed_by";

/// Something the agent asks and waits for.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct NewRequest {
    pub kind: RequestKind,
    pub session_id: String,
    /// The JSON-RPC ID the answer goes back to.
    pub request_id: Value,
    /// The tool call that asks.
    pub agent_tool_id: Option<String>,
    /// What the request says about that tool call. The agent may not have sent the call before.
    pub tool_call: Option<ToolCallChange>,
    /// The tool of an MCP server that the call is to, when the request itself says so.
    pub server_call: Option<ServerCall>,
    /// The text of a question. An approval has none.
    pub message: Option<String>,
    /// The choices of an approval, or the form of a question.
    pub options: Value,
    pub extra: Map<String, Value>,
}

impl NewRequest {
    /// The option that allows this one call and no later one.
    pub fn allow_once(&self) -> Option<Answer> {
        let options = self.options.as_array()?;
        let option = options.iter().find(|one| one["kind"] == "allow_once")?;
        let option_id = option["optionId"].as_str()?.to_string();
        Some(Answer::Chosen { option_id })
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum Answer {
    /// One of an approval's options.
    Chosen { option_id: String },
    /// The values of a question's form.
    Filled { values: Map<String, Value> },
    /// The user will not answer the question, and the turn goes on.
    Declined,
    /// The turn was cancelled or ended first.
    Cancelled,
}

impl Answer {
    pub fn fits(&self, kind: RequestKind) -> bool {
        match self {
            Answer::Chosen { .. } => kind == RequestKind::Approval,
            Answer::Filled { .. } | Answer::Declined => kind == RequestKind::Question,
            Answer::Cancelled => true,
        }
    }

    /// The `result` of the JSON-RPC reply that carries the answer.
    pub fn to_reply(&self, kind: RequestKind) -> Value {
        match self {
            Answer::Chosen { option_id } => {
                json!({ "outcome": { "outcome": "selected", "optionId": option_id } })
            }
            Answer::Filled { values } => json!({ "action": "accept", "content": values }),
            Answer::Declined => json!({ "action": "decline" }),
            Answer::Cancelled if kind == RequestKind::Approval => {
                json!({ "outcome": { "outcome": "cancelled" } })
            }
            Answer::Cancelled => json!({ "action": "cancel" }),
        }
    }

    /// The answer as its row keeps it.
    pub fn to_column(&self) -> Value {
        match self {
            Answer::Chosen { option_id } => json!(option_id),
            Answer::Filled { .. } | Answer::Declined => self.to_reply(RequestKind::Question),
            Answer::Cancelled => json!("cancelled"),
        }
    }
}

/// The reply to a prompt, which ends its turn.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct PromptEnd {
    /// As the agent gave it. `None` when the prompt failed with an error.
    pub stop_reason: Option<String>,
    pub error: Option<String>,
    /// The turn's token counts, as sent.
    pub tokens: Option<Value>,
    pub extra: Map<String, Value>,
}

/// One write to the record, by row. The store carries them out in order.
#[derive(Debug, Clone, PartialEq)]
pub enum RecordWrite {
    Row(Patch),
    /// Makes the message of a prompt that is about to be sent. Its text and attachments come from the queued prompt,
    /// whose row goes.
    TakePrompt {
        prompt_id: String,
        message: Patch,
    },
    /// Takes a prompt out of the queue for good.
    DropPrompt {
        prompt_id: String,
    },
    /// New text at the end of a message that is still being written.
    AppendText {
        message_id: String,
        text: String,
    },
    FinishMessage {
        message_id: String,
    },
    ToolInput {
        id: String,
        text: String,
    },
    ToolOutput {
        id: String,
        text: String,
        is_final: bool,
    },
    AppendToolOutput {
        id: String,
        text: String,
    },
    ToolDiffs {
        id: String,
        diffs: Vec<WholeDiff>,
    },
    /// Adds images to the attachments of a message or a tool call.
    Images {
        table: Table,
        id: String,
        images: Vec<Image>,
    },
    /// Figures of a plan. They are of the agent whose segment this is.
    Quota {
        segment_id: String,
        meters: Vec<MeterNews>,
    },
    /// The account of the agent whose segment this is.
    Account {
        segment_id: String,
        account: Account,
    },
    CutShort {
        chat_id: String,
    },
}
