//! The rows of the record, as the store keeps them and as the API sends them.
//!
//! Times are UTC milliseconds. `change` is the helper-wide number of the write that last touched the row.
//! `extra` holds fields an agent sent that the row has no column for.

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use ts_rs::TS;

use crate::artefact::{Artefact, ArtefactVersion};
use crate::attachment::Attachment;
use crate::mcp_use::StartedServer;
use crate::options::{SessionOptions, SlashCommand};

/// One row of any table, with the table's name beside it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(tag = "table", content = "row", rename_all = "snake_case")]
pub enum Row {
    Chat(Chat),
    Project(Project),
    Segment(Segment),
    Turn(Turn),
    Message(Message),
    ToolCall(ToolCall),
    Subagent(Subagent),
    Approval(Approval),
    Question(Question),
    Summary(Summary),
    OutsideSession(OutsideSession),
    Usage(Usage),
    Layout(Layout),
    Artefact(Artefact),
    ArtefactVersion(ArtefactVersion),
    /// The helper's own. A client reads the queue in the chat's row.
    #[ts(skip)]
    QueuedPrompt(QueuedPrompt),
}

impl Row {
    pub fn change(&self) -> i64 {
        match self {
            Row::Chat(row) => row.change,
            Row::Project(row) => row.change,
            Row::Segment(row) => row.change,
            Row::Turn(row) => row.change,
            Row::Message(row) => row.change,
            Row::ToolCall(row) => row.change,
            Row::Subagent(row) => row.change,
            Row::Approval(row) => row.change,
            Row::Question(row) => row.change,
            Row::Summary(row) => row.change,
            Row::OutsideSession(row) => row.change,
            Row::Usage(row) => row.change,
            Row::Layout(row) => row.change,
            Row::Artefact(row) => row.change,
            Row::ArtefactVersion(row) => row.change,
            Row::QueuedPrompt(row) => row.change,
        }
    }

    /// The row's place in its chat's thread. `None` for a row that has no place of its own there.
    pub fn thread_position(&self) -> Option<i64> {
        match self {
            Row::Message(row) => Some(row.position),
            Row::ToolCall(row) => Some(row.position),
            Row::Approval(row) => Some(row.position),
            Row::Question(row) => Some(row.position),
            Row::Chat(_)
            | Row::Project(_)
            | Row::Segment(_)
            | Row::Turn(_)
            | Row::Subagent(_)
            | Row::Summary(_)
            | Row::OutsideSession(_)
            | Row::Usage(_)
            | Row::Layout(_)
            | Row::Artefact(_)
            | Row::ArtefactVersion(_)
            | Row::QueuedPrompt(_) => None,
        }
    }

    /// The turn that a row of a chat's thread belongs to.
    pub fn turn_id(&self) -> Option<&str> {
        match self {
            Row::Message(row) => Some(&row.turn_id),
            Row::ToolCall(row) => Some(&row.turn_id),
            Row::Approval(row) => Some(&row.turn_id),
            Row::Question(row) => Some(&row.turn_id),
            Row::Subagent(row) => Some(&row.turn_id),
            Row::Usage(row) => Some(&row.turn_id),
            Row::Chat(_)
            | Row::Project(_)
            | Row::Segment(_)
            | Row::Turn(_)
            | Row::Summary(_)
            | Row::OutsideSession(_)
            | Row::Layout(_)
            | Row::Artefact(_)
            | Row::ArtefactVersion(_)
            | Row::QueuedPrompt(_) => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Table {
    Chat,
    Project,
    Segment,
    Turn,
    Message,
    ToolCall,
    Subagent,
    Approval,
    Question,
    Summary,
    OutsideSession,
    Usage,
    Layout,
    Artefact,
    ArtefactVersion,
    QueuedPrompt,
}

impl Table {
    /// The table's name in the database and in a row sent to a client.
    pub fn name(self) -> &'static str {
        match self {
            Table::Chat => "chat",
            Table::Project => "project",
            Table::Segment => "segment",
            Table::Turn => "turn",
            Table::Message => "message",
            Table::ToolCall => "tool_call",
            Table::Subagent => "subagent",
            Table::Approval => "approval",
            Table::Question => "question",
            Table::Summary => "summary",
            Table::OutsideSession => "outside_session",
            Table::Usage => "usage",
            Table::Layout => "layout",
            Table::Artefact => "artefact",
            Table::ArtefactVersion => "artefact_version",
            Table::QueuedPrompt => "queued_prompt",
        }
    }
}

/// A change to one row: the fields to set, by column name. A row that does not exist yet is created.
/// `extra` is merged into what the row holds. Every other field is replaced.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Patch {
    pub table: Table,
    pub id: String,
    pub fields: Map<String, Value>,
}

/// `agent`, `source`, `is_shared`, `queue`, `turn_started_at` and `child` are read from other tables with the row. The store sends the chat again
/// when they change. The store sets `activity_change`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
pub struct Chat {
    pub id: String,
    /// Null for a chat in a folder outside any repo.
    pub project_id: Option<String>,
    /// The working folder.
    pub folder: String,
    /// The agent's title for the chat.
    pub title: Option<String>,
    /// The title the user typed, or that the chat which started this one gave it. It wins over `title`.
    pub title_by_user: Option<String>,
    pub origin: Origin,
    /// Set for a chat that another chat started.
    pub parent_chat_id: Option<String>,
    pub parent_turn_id: Option<String>,
    /// How it goes with what the other chat asked. Null for a chat that no other one started.
    pub child: Option<ChildOrigin>,
    /// False once any part of the chat's trace is gone.
    pub trace_whole: bool,
    pub mode: Option<String>,
    pub model: Option<String>,
    pub effort: Option<String>,
    pub archived_at: Option<i64>,
    /// The change number the user has seen this chat up to.
    pub seen_change: i64,
    /// Why the last start failed.
    pub last_error: Option<String>,
    /// A chat waits for an answer while a chat that it started does.
    pub state: ChatStatus,
    /// True while the waiting prompts stay in the queue until the user sends them.
    pub queue_held: bool,
    pub queue_held_reason: Option<HoldReason>,
    /// One line on what the chat does now, or did last.
    pub activity: Option<String>,
    /// The agent of the newest segment. Null for a chat with no segment.
    pub agent: Option<Agent>,
    /// Every agent that the chat used, each once, the newest first.
    pub agents: Vec<Agent>,
    /// The source of the newest segment, or `live` for a chat with none.
    pub source: SegmentSource,
    /// Whether the chat is in the session that another program started it in, so that both can add to it.
    pub is_shared: bool,
    /// The prompts that wait to be sent, in order.
    pub queue: Vec<WaitingPrompt>,
    /// When the running turn started. Null with none running.
    pub turn_started_at: Option<i64>,
    /// Goes up when the chat is rebuilt or deleted. A client then drops what it holds of the chat and asks
    /// for its history again.
    pub generation: i64,
    pub created_at: i64,
    pub last_activity_at: i64,
    /// The change number of the write that last set `last_activity_at`. The chat list has the highest first. A time is
    /// no guide to the order, because the clock can jump back. A chat that another program runs has the number of the chat
    /// before it in time, and those with the same number are in the order of `last_activity_at`.
    pub activity_change: i64,
    pub change: i64,
    pub extra: Map<String, Value>,
}

/// What another chat asked of a chat that it started, and how that goes. It is about the chat's first turn only.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct ChildOrigin {
    pub parent_chat_id: String,
    /// The turn that started the chat.
    pub parent_turn_id: String,
    pub prompt: String,
    /// `running` also while the chat waits for a place and while its agent starts.
    pub status: TurnStatus,
    pub started_at: i64,
    pub ended_at: Option<i64>,
}

/// A git repo, which its chats are grouped under.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
pub struct Project {
    pub id: String,
    pub name: String,
    /// The address of the repo's remote, such as `example.com/team/lists`, whether it is reached by SSH or HTTPS.
    /// Null for a repo with no remote, which is known by its path.
    pub remote: Option<String>,
    /// Where the repo was when it was first found.
    pub path: Option<String>,
    pub change: i64,
    pub extra: Map<String, Value>,
}

/// A prompt in a chat's queue. Its ID becomes the ID of the turn that it starts, if it starts one.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct WaitingPrompt {
    pub id: String,
    pub text: String,
    pub attachments: Vec<Attachment>,
    /// The agent has it, and takes it into the turn that runs at its next step.
    pub goes_in: bool,
}

/// What the chat does now. `approval` and `question` are a turn that waits for the user.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum ChatStatus {
    /// It may also be asleep, with no agent running. The next prompt wakes it.
    Idle,
    /// A process is starting for a prompt or summary.
    Starting,
    Working,
    /// A cancel is under way. A prompt that comes now waits, and is held once the turn has ended.
    Stopping,
    Approval,
    Question,
}

/// Why the waiting prompts are held.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum HoldReason {
    /// The turn before them failed.
    TurnFailed,
    /// The user cancelled the turn before them.
    Cancelled,
    /// The agent did not start. The chat's `last_error` says why.
    StartFailed,
    /// The agent stopped by itself, or the helper did.
    AgentStopped,
    /// The chat's session is open in another program, or nothing could tell whether it is.
    OpenElsewhere,
    /// As many chats as may be awake are working. The helper sends the prompt of a subagent once there is a place.
    NoPlace,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum Origin {
    Jdesk,
    /// Its agent starts while the user types the first message. No list has it until the message is sent.
    Prepared,
    Outside,
}

/// One stretch of a chat in one agent session.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
pub struct Segment {
    pub id: String,
    pub chat_id: String,
    /// The segment's place among its chat's segments.
    pub position: i64,
    pub agent: Agent,
    /// The agent's own ID for the session.
    pub session_id: Option<String>,
    pub adapter_version: Option<String>,
    pub engine_version: Option<String>,
    /// What the session lets the user choose. Null until it is open.
    pub options: Option<SessionOptions>,
    /// The slash commands the session offers. Null until the agent has sent them.
    pub commands: Option<Vec<SlashCommand>>,
    /// The number the next line from the agent gets. Row IDs are built from it.
    pub next_line: i64,
    /// True until the handover text has gone out.
    pub handover_pending: bool,
    /// The text that waits, when the user has seen it. With none, the helper makes it when it is needed.
    /// The helper's own.
    #[serde(default, skip_serializing)]
    #[ts(skip)]
    pub handover_text: Option<String>,
    pub source: SegmentSource,
    /// The session that the segment's own starts as a copy of.
    pub fork_of: Option<String>,
    /// The MCP servers that the agent started with. The helper's own.
    #[serde(default, skip_serializing)]
    #[ts(skip)]
    pub servers: Option<Vec<StartedServer>>,
    /// The hash of the introduction that the session has been given. The helper's own.
    #[serde(default, skip_serializing)]
    #[ts(skip)]
    pub introduction: Option<String>,
    pub read_cursor: Option<String>,
    /// True when a read did not reach the chat's first message.
    pub read_short: bool,
    /// True while it has only what the user and the agent said. The rest comes when the chat is opened.
    pub messages_only: bool,
    pub hidden: bool,
    pub started_at: i64,
    pub ended_at: Option<i64>,
    pub change: i64,
    pub extra: Map<String, Value>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum Agent {
    Claude,
    Codex,
    Antigravity,
}

impl Agent {
    pub const ALL: [Agent; 3] = [Agent::Claude, Agent::Codex, Agent::Antigravity];

    /// The name in the database and in the API.
    pub fn name(self) -> &'static str {
        match self {
            Agent::Claude => "claude",
            Agent::Codex => "codex",
            Agent::Antigravity => "antigravity",
        }
    }

    /// The name that the user reads.
    pub fn title(self) -> &'static str {
        match self {
            Agent::Claude => "Claude",
            Agent::Codex => "Codex",
            Agent::Antigravity => "Antigravity",
        }
    }
}

/// How a segment's rows arrived: from a session jdesk ran, or from one it read or loaded.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum SegmentSource {
    Live,
    Read,
    Load,
}

/// A session that an agent lists and that jdesk did not start.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct OutsideSession {
    pub id: String,
    pub agent: Agent,
    /// The agent's own ID for the session.
    pub session_id: String,
    pub project_id: Option<String>,
    /// The session's working folder.
    pub folder: String,
    pub title: Option<String>,
    /// When the session last changed, as the agent says.
    pub updated_at: i64,
    /// The same time just after jdesk loaded the session, because a load can move it. Null for an agent whose sessions are
    /// read.
    pub updated_after_load: Option<i64>,
    /// What `updated_at` was when the session was last read. The helper's own.
    #[serde(default, skip_serializing)]
    #[ts(skip)]
    pub updated_when_read: Option<i64>,
    /// What `updated_at` was when the session could not be read in the background. The helper's own.
    #[serde(default, skip_serializing)]
    #[ts(skip)]
    pub updated_when_failed: Option<i64>,
    /// The model of the session's last reply, as its agent last told it. The helper's own.
    #[serde(default, skip_serializing)]
    #[ts(skip)]
    pub model: Option<String>,
    /// The effort level of the same reply. The helper's own.
    #[serde(default, skip_serializing)]
    #[ts(skip)]
    pub effort: Option<String>,
    /// The chat that the session became.
    pub chat_id: Option<String>,
    /// True once its chat is deleted, or the agent no longer lists the session.
    pub hidden: bool,
    pub change: i64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
pub struct Turn {
    pub id: String,
    pub segment_id: String,
    /// The turn's place among its segment's turns.
    pub position: i64,
    pub kind: TurnKind,
    pub status: TurnStatus,
    /// The turn has had no news for a while. It is still running.
    pub stalled: bool,
    /// The PC slept while the turn was running.
    pub slept: bool,
    /// As the agent gave it.
    pub stop_reason: Option<String>,
    pub error: Option<String>,
    pub cancel_step: Option<CancelStep>,
    /// The agent's plan entries.
    pub plan: Option<Value>,
    pub started_at: i64,
    pub ended_at: Option<i64>,
    /// The start of what the user asked, 300 characters at most. Null for a turn with no prompt.
    pub prompt_start: Option<String>,
    pub change: i64,
    pub extra: Map<String, Value>,
}

/// `late` is a turn the agent started with no prompt open. `answer` is one whose prompt is the answer to a question.
/// `summary` is one that writes a summary of the chat.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum TurnKind {
    Prompt,
    Late,
    Answer,
    Summary,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum TurnStatus {
    Running,
    Ended,
    Cancelled,
    CutShort,
    Failed,
}

/// The step of a cancel that ended the turn.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum CancelStep {
    CancelSent,
    InputClosed,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
pub struct Message {
    pub id: String,
    pub turn_id: String,
    pub chat_id: String,
    /// The message's place in the chat's thread, which it shares with tool calls, approvals and questions.
    pub position: i64,
    pub role: Role,
    /// Set when a subagent wrote the message.
    pub subagent_id: Option<String>,
    /// Groups the pieces of one reply.
    pub agent_message_id: Option<String>,
    /// The whole text, or its start when `text_bytes` is set.
    pub text: String,
    /// The length of the whole text in bytes of UTF-8. Set when the text is too long for the row.
    pub text_bytes: Option<i64>,
    /// Set when the text is in a content file. A long message has none while it is still being written.
    pub content_hash: Option<String>,
    /// The images and files that go with the message.
    pub attachments: Vec<Attachment>,
    /// False while the message is still being written.
    pub r#final: bool,
    pub change: i64,
    pub extra: Map<String, Value>,
}

/// `handover` is the text jdesk sends to start a segment.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum Role {
    User,
    Agent,
    Thought,
    Handover,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
pub struct ToolCall {
    pub id: String,
    pub turn_id: String,
    pub chat_id: String,
    /// The call's place in the chat's thread.
    pub position: i64,
    /// The agent's own ID for the call.
    pub agent_tool_id: String,
    /// Set when a subagent made the call.
    pub subagent_id: Option<String>,
    pub subagent_title: Option<String>,
    /// As the agent gave it, like `status`. A value jdesk does not know is kept.
    pub kind: String,
    pub title: String,
    pub status: String,
    /// The paths the call touched.
    pub locations: Vec<String>,
    #[serde(skip_serializing)]
    #[ts(skip)]
    pub input_preview: Option<String>,
    #[serde(skip_serializing)]
    #[ts(skip)]
    pub input_hash: Option<String>,
    #[serde(skip_serializing)]
    #[ts(skip)]
    pub output_preview: Option<String>,
    #[serde(skip_serializing)]
    #[ts(skip)]
    pub output_hash: Option<String>,
    #[serde(default)]
    pub has_text: bool,
    /// They count as changes only when `status` is `completed`.
    pub diffs: Vec<FileDiff>,
    /// The content hashes of the images in the output.
    pub attachments: Vec<String>,
    pub long_running: bool,
    pub started_at: i64,
    pub ended_at: Option<i64>,
    pub change: i64,
    pub extra: Map<String, Value>,
}

/// One change that a tool call made to a file. An agent may send the change of one file in several parts.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
pub struct FileDiff {
    pub path: String,
    /// How many lines the change adds.
    pub added: i64,
    pub removed: i64,
    /// The content file with the change as a unified diff. It has the changed parts and no file names.
    pub diff_hash: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
pub struct Subagent {
    pub id: String,
    pub chat_id: String,
    pub turn_id: String,
    pub agent_session_id: Option<String>,
    /// The ID of the tool call that started the subagent.
    pub agent_tool_id: Option<String>,
    /// The subagent that started this one. `None` when the chat's own agent did.
    pub parent_subagent_id: Option<String>,
    pub title: Option<String>,
    pub kind: Option<String>,
    /// The model that runs it, by the agent's own name.
    pub model: Option<String>,
    pub effort: Option<String>,
    /// As the agent gave it, such as `running` or `idle`.
    pub state: String,
    pub stop_reason: Option<String>,
    /// Where the subagent started in the chat's thread: at the call that started it, or else at the first thing it
    /// said or did.
    pub position: Option<i64>,
    /// The start of what the subagent was asked, 300 characters at most. Null when its agent does not send it.
    pub prompt_start: Option<String>,
    /// The start of its answer, in the same way. Null until it is done.
    pub answer_start: Option<String>,
    pub started_at: i64,
    pub ended_at: Option<i64>,
    pub change: i64,
    pub extra: Map<String, Value>,
}

/// Permission the agent asks for. `kind`, `title`, `command` and `locations` are those of the tool call it is for,
/// as they were when the agent asked.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
pub struct Approval {
    pub id: String,
    pub turn_id: String,
    pub chat_id: String,
    /// The approval's place in the chat's thread.
    pub position: i64,
    /// The tool call that asked.
    pub tool_call_id: Option<String>,
    /// The JSON-RPC ID the answer goes back to.
    pub request_id: Value,
    /// Set when a subagent asked.
    pub subagent_id: Option<String>,
    pub subagent_title: Option<String>,
    /// As the agent gave it.
    pub kind: String,
    pub title: String,
    /// The whole command, for a call that runs one and says which.
    pub command: Option<String>,
    pub locations: Vec<String>,
    /// The choices, as ACP gives them: `{ "optionId", "name", "kind" }`.
    pub options: Value,
    pub asked_at: i64,
    pub answered_at: Option<i64>,
    /// The ID of the chosen option. `"cancelled"` when the turn ended first.
    pub answer: Option<Value>,
    pub change: i64,
    pub extra: Map<String, Value>,
}

/// A question the agent asks, as a form.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
pub struct Question {
    pub id: String,
    pub turn_id: String,
    pub chat_id: String,
    /// The question's place in the chat's thread.
    pub position: i64,
    /// The tool call that asked.
    pub tool_call_id: Option<String>,
    /// The JSON-RPC ID the answer goes back to. Null for a question whose answer goes to the agent as a prompt. Such a
    /// question can stay open after its turn.
    pub request_id: Option<Value>,
    /// Set when a subagent asked.
    pub subagent_id: Option<String>,
    pub subagent_title: Option<String>,
    pub message: String,
    /// The form's JSON schema. Its properties keep the agent's order.
    pub options: Value,
    pub asked_at: i64,
    pub answered_at: Option<i64>,
    /// `{ "action": "accept", "content": { ... } }` or `{ "action": "decline" }`. `"cancelled"` when the turn ended first.
    pub answer: Option<Value>,
    pub change: i64,
    pub extra: Map<String, Value>,
}

/// A summary of a chat, written by a model that read the chat.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct Summary {
    pub id: String,
    pub chat_id: String,
    /// The project of the chat. Null for a chat in a folder outside any repo.
    pub project_id: Option<String>,
    pub agent: Agent,
    /// Null for one that the chat's own agent wrote in a turn, and for the agent's own default.
    pub model: Option<String>,
    /// In how many parts the chat was read. More than one for a chat that was too long for the model.
    pub parts: i64,
    /// The whole reply, with secrets hidden.
    pub raw: String,
    /// The newest turn that had ended when the chat was read. The helper's own.
    #[serde(default, skip_serializing)]
    #[ts(skip)]
    pub last_turn_id: Option<String>,
    pub written_at: i64,
    pub change: i64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
pub struct Usage {
    pub id: String,
    pub turn_id: String,
    pub subagent_id: Option<String>,
    pub context_used: Option<i64>,
    pub context_size: Option<i64>,
    /// Token counts by model, with those of the whole turn under `total`.
    pub tokens: Option<Value>,
    /// What the session has cost up to this turn, in the currency that `extra` names.
    pub cost: Option<f64>,
    pub change: i64,
    pub extra: Map<String, Value>,
}

/// Where the interface's panels are. There is one row, with the ID `layout`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
pub struct Layout {
    pub id: String,
    pub layout: PanelLayout,
    pub change: i64,
}

impl Layout {
    pub const ID: &'static str = "layout";
}

/// The names are the interface's own, and the helper does not check them.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct PanelLayout {
    pub docks: Docks,
    pub folded: Vec<String>,
    pub hidden: Vec<String>,
    /// The projects that the user gave a place in the chat list, in order.
    #[serde(default)]
    pub projects: Vec<String>,
    /// How wide an open artefact is, in CSS pixels. Null for the width it starts with.
    #[serde(default)]
    pub artefact_width: Option<u32>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct Docks {
    pub left: Dock,
    pub right: Dock,
    pub bottom: Dock,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct Dock {
    pub is_open: bool,
    /// In the order they are shown.
    pub panels: Vec<String>,
    /// In CSS pixels. Null for a dock that has the size it starts with.
    #[serde(default)]
    pub width: Option<u32>,
}

/// A prompt that waits to be sent. The row goes when it is sent or taken out of the queue.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
pub struct QueuedPrompt {
    pub id: String,
    pub chat_id: String,
    /// The prompt's place in the chat's queue.
    pub position: i64,
    pub text: String,
    /// The images and files to send with the prompt.
    pub attachments: Vec<Attachment>,
    /// The agent has it, and takes it into the turn that runs at its next step.
    pub goes_in: bool,
    pub created_at: i64,
    pub change: i64,
    pub extra: Map<String, Value>,
}
