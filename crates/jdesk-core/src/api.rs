//! The messages of the API: JSON-RPC 2.0 over one WebSocket.
//!
//! These types are the source of the interface's TypeScript types. `pnpm types` writes them.

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use ts_rs::TS;

use crate::artefact::Answers;
use crate::attachment::Attachment;
use crate::mcp_server::McpServer;
use crate::mcp_use::ChatServer;
use crate::options::{OptionKind, SessionOptions, SlashCommand};
use crate::page_log::{PageLine, PageSource};
use crate::project_summary::ProjectSummary;
use crate::quota::QuotaMeter;
use crate::record::{Agent, Layout, PanelLayout, Role, Row};
use crate::settings::Settings;
use crate::shared_server::FoundServer;
use crate::trust::FolderRun;

/// Goes up when a message or a row changes in a way that breaks an older interface.
pub const API_VERSION: u32 = 8;

/// The parameters of one method, which name the method and the reply it gets.
pub trait Method {
    const NAME: &'static str;
    type Reply;
}

/// Every method that the helper answers. One that is not in the list is an unknown one.
pub const METHODS: [&str; 67] = [
    HelloParams::NAME,
    ChatsListParams::NAME,
    ChatHistoryParams::NAME,
    ChatChangesParams::NAME,
    ChatSubagentsParams::NAME,
    ChatArtefactsParams::NAME,
    ArtefactsListParams::NAME,
    ArtefactOpenParams::NAME,
    ArtefactSetScriptsParams::NAME,
    ArtefactSaveAnswersParams::NAME,
    ChangesSinceParams::NAME,
    UsageGetParams::NAME,
    LayoutGetParams::NAME,
    LayoutSetParams::NAME,
    AgentsListParams::NAME,
    FolderInspectParams::NAME,
    FolderTrustParams::NAME,
    FolderFilesParams::NAME,
    ChatPrepareParams::NAME,
    ChatStartParams::NAME,
    ChatWakeParams::NAME,
    ChatPromptParams::NAME,
    ChatRemovePromptParams::NAME,
    ChatReleaseQueueParams::NAME,
    ChatCancelParams::NAME,
    ChatSetOptionParams::NAME,
    ChatPreviewHandoverParams::NAME,
    ChatHandoverParams::NAME,
    ChatSeenParams::NAME,
    ChatRenameParams::NAME,
    ChatArchiveParams::NAME,
    ChatDeleteParams::NAME,
    ApprovalAnswerParams::NAME,
    QuestionAnswerParams::NAME,
    SummaryWriteParams::NAME,
    SummaryWorkParams::NAME,
    ProjectSummaryParams::NAME,
    ProjectUpdateCostParams::NAME,
    ProjectUpdateSummaryParams::NAME,
    ChatServersParams::NAME,
    SearchFindParams::NAME,
    OutsideRefreshParams::NAME,
    OutsideReadParams::NAME,
    OutsideFollowParams::NAME,
    OutsideForkParams::NAME,
    OutsideHolderParams::NAME,
    OutsideCloseParams::NAME,
    OutsideArchiveParams::NAME,
    ServersListParams::NAME,
    ServersSaveParams::NAME,
    ServersRemoveParams::NAME,
    ServersFoundParams::NAME,
    ServersShareParams::NAME,
    ServersImagesParams::NAME,
    ServersSetImageParams::NAME,
    SettingsGetParams::NAME,
    SettingsSetParams::NAME,
    BackupSetFolderParams::NAME,
    BackupRunParams::NAME,
    BackupAccessParams::NAME,
    BackgroundGetParams::NAME,
    BackgroundSetParams::NAME,
    ScreenSetParams::NAME,
    PageLogParams::NAME,
    ReportGetParams::NAME,
    AgentsCheckParams::NAME,
    SetupGetParams::NAME,
];

/// The protocol's own version, `"2.0"` in every message.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
pub enum Protocol {
    #[serde(rename = "2.0")]
    JSONRPC2,
}

/// Chosen by the client, and sent back with the reply.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(untagged)]
pub enum RequestID {
    Number(i64),
    Text(String),
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
pub struct RequestMessage {
    pub jsonrpc: Protocol,
    pub id: RequestID,
    pub method: String,
    #[serde(default)]
    pub params: Value,
}

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
pub struct ReplyMessage {
    pub jsonrpc: Protocol,
    pub id: RequestID,
    pub result: Value,
}

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
pub struct ErrorMessage {
    pub jsonrpc: Protocol,
    /// Null when the request was too broken to read its ID.
    pub id: Option<RequestID>,
    pub error: ErrorBody,
}

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
pub struct ErrorBody {
    /// The JSON-RPC number.
    pub code: i32,
    pub message: String,
    pub data: ErrorData,
}

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
pub struct ErrorData {
    pub code: ErrorCode,
}

/// The reason for an error, for code to act on.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum ErrorCode {
    /// The message is not a JSON-RPC request.
    BadRequest,
    UnknownMethod,
    BadParams,
    /// The first message was not `hello`. The socket closes.
    HelloFirst,
    /// The client speaks another version of the API. The socket closes.
    WrongVersion,
    /// The page secret is missing or wrong. The user signs in again with `jdesk open`. The socket closes.
    NotSignedIn,
    UnknownChat,
    /// There is no such approval or question.
    UnknownRequest,
    /// The agent can't be started on this PC.
    AgentUnavailable,
    /// The agent is installed and can't be started as it is. The message says what to do.
    AgentNotReady,
    /// The agent did not do what it was asked beside the chats. The message has the reason.
    AgentFailed,
    /// The agent did not take the model, the effort level or the mode.
    OptionRefused,
    FolderMissing,
    /// The folder would make the agent run something that has not been allowed. `folder.inspect` lists it.
    FolderNotTrusted,
    /// The folder's list is not the one that was shown.
    FolderChanged,
    /// An attachment is not in the store. The client uploads it again.
    ContentMissing,
    UnknownArtefact,
    /// As many chats as may be awake are working.
    LiveLimit,
    /// Too little memory is free to start an agent.
    LowMemory,
    /// The work to cancel has ended.
    NotRunning,
    /// The request was answered first by someone else, or its turn has ended.
    AlreadyAnswered,
    /// The prompt has left the queue.
    NotQueued,
    /// The text of the handover is not the one that was shown.
    PreviewChanged,
    /// The chat's session is open in another program, or nothing could tell whether it is. Nothing was sent.
    OpenElsewhere,
    /// The program that has the chat's session open was asked to close and did not. Nothing was sent.
    NotClosed,
    /// The chat works or waits for an answer, so it can't be archived or deleted now.
    TurnRunning,
    /// The agent no longer has the session from outside jdesk.
    SessionGone,
    /// Summaries are off in the settings.
    SummariesOff,
    /// The folder can't take the backups. The message says why.
    BackupFolderRefused,
    /// Windows did not add, take away or show the task that keeps jdesk running. The message says why.
    BackgroundFailed,
    /// Nothing was said in the chat, so there is nothing to sum up.
    NothingSaid,
    /// The chat is archived or another program runs it, so it takes no prompt.
    ReadOnly,
    /// The helper failed. Its log has the reason.
    Internal,
}

/// A message the helper sends without being asked.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
pub struct HelperMessage {
    pub jsonrpc: Protocol,
    #[serde(flatten)]
    pub event: HelperEvent,
}

impl HelperMessage {
    pub fn new(event: HelperEvent) -> HelperMessage {
        HelperMessage {
            jsonrpc: Protocol::JSONRPC2,
            event,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(tag = "method", content = "params", rename_all = "snake_case")]
pub enum HelperEvent {
    Changed(Changed),
    Stream(Stream),
    Gone(Gone),
    /// The client has missed messages. It catches up with `changes.since`,
    /// from the last change number it had before this message.
    Behind,
    /// `agents.list` has something new to give.
    AgentsChanged,
    /// The figures of a plan in `usage.get` are new.
    QuotaChanged,
    /// `servers.list`, `servers.images` or `settings.get` has something new to give.
    SettingsChanged,
    /// `summary.work` or `project.summary` has something new to give.
    SummaryWorkChanged,
    /// Sent every five seconds.
    Heartbeat,
}

/// The rows of one write, each as it is after the write.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
pub struct Changed {
    pub change: i64,
    pub rows: Vec<Row>,
}

/// New text at the end of a message that is still being written. The message's row comes first, in a `changed`,
/// and its text is saved about four times a second. A client adds the text when `offset` is the length of the text
/// it holds, and otherwise waits for the next `changed`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
pub struct Stream {
    /// The message's ID.
    pub id: String,
    /// Where the text starts, in UTF-16 units, as JavaScript counts the length of a string.
    pub offset: usize,
    pub text: String,
}

/// A chat was rebuilt or deleted. The client drops the rows it holds of the chat, except the chat's own row,
/// and then asks for `chat.history` again. It does the same when `changes.since`
/// brings a chat's row with a new `generation`, once it has the last page.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
pub struct Gone {
    pub chat_id: String,
    pub generation: i64,
    pub change: i64,
}

/// The first message on every connection.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct HelloParams {
    pub api_version: u32,
    /// From the fragment of the address that `/start` redirects to.
    #[ts(optional = nullable)]
    pub page_secret: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
pub struct HelloReply {
    pub api_version: u32,
    /// The helper's own version.
    pub version: String,
    /// New each time the helper starts. A client that held rows from another run drops them all and loads again,
    /// because the database may be an older one that was put back.
    pub run_id: String,
    /// The change number now. Every later write reaches this client as a `changed` message.
    pub change: i64,
    /// The methods that this helper answers. A client hides what needs any other one.
    pub methods: Vec<String>,
}

impl Method for HelloParams {
    const NAME: &'static str = "hello";
    type Reply = HelloReply;
}

/// Asks for a page of the chats, the latest activity first. Those that are archived are in it too.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct ChatsListParams {
    /// The `next` of the page before. Leave it out for the first page.
    #[ts(optional = nullable)]
    pub after: Option<String>,
    /// From 1 to 200. 50 when left out.
    #[ts(optional = nullable)]
    pub limit: Option<u32>,
}

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
pub struct ChatsListReply {
    /// The change number of the snapshot the page was read from.
    pub change: i64,
    /// The chats in order. After them come every project, on the first page only, and each chat's newest segment, its newest turn with that turn's segment,
    /// its newest summary, and its approvals and questions that wait for an answer.
    pub rows: Vec<Row>,
    /// Where the next page starts. Null on the last page.
    pub next: Option<String>,
}

impl Method for ChatsListParams {
    const NAME: &'static str = "chats.list";
    type Reply = ChatsListReply;
}

/// Asks for a page of one chat's thread, newest first.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct ChatHistoryParams {
    pub chat_id: String,
    /// The `before` of the page before: only rows at a lower position. Leave it out for the newest page.
    #[ts(optional = nullable)]
    pub before: Option<i64>,
    /// From 1 to 200. 50 when left out.
    #[ts(optional = nullable)]
    pub limit: Option<u32>,
}

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
pub struct ChatHistoryReply {
    /// The change number of the snapshot the page was read from.
    pub change: i64,
    /// Messages, tool calls, approvals and questions, by position with the newest first. After them come the turns
    /// they belong to, with their segments, subagents and usage. A turn that spans two pages comes with both.
    pub rows: Vec<Row>,
    /// Where the next page starts. Null once the start of the chat is reached.
    pub before: Option<i64>,
}

impl Method for ChatHistoryParams {
    const NAME: &'static str = "chat.history";
    type Reply = ChatHistoryReply;
}

/// Asks for every change that a chat's tool calls made to a file.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct ChatChangesParams {
    pub chat_id: String,
}

/// One part of a chat, whole.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
pub struct ChatRowsReply {
    /// The change number of the snapshot the rows were read from.
    pub change: i64,
    pub rows: Vec<Row>,
}

/// It gets the tool calls that changed a file, with their turns and the chat's segments.
impl Method for ChatChangesParams {
    const NAME: &'static str = "chat.changes";
    type Reply = ChatRowsReply;
}

/// Asks for every subagent of a chat, however old.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct ChatSubagentsParams {
    pub chat_id: String,
}

/// It gets the subagents, the turns that started a subagent or a chat, and the chat's segments. What a subagent said and
/// did is in `chat.history`.
impl Method for ChatSubagentsParams {
    const NAME: &'static str = "chat.subagents";
    type Reply = ChatRowsReply;
}

/// Asks for every artefact of a chat, with all its versions.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct ChatArtefactsParams {
    pub chat_id: String,
}

impl Method for ChatArtefactsParams {
    const NAME: &'static str = "chat.artefacts";
    type Reply = ChatRowsReply;
}

/// Asks for a page of the artefacts of every chat, the newest first.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct ArtefactsListParams {
    /// The `next` of the page before. Leave it out for the first page.
    #[ts(optional = nullable)]
    pub after: Option<String>,
    /// From 1 to 200. 50 when left out.
    #[ts(optional = nullable)]
    pub limit: Option<u32>,
}

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
pub struct ArtefactsListReply {
    /// The change number of the snapshot the page was read from.
    pub change: i64,
    /// The artefacts in order, and then every version of each.
    pub rows: Vec<Row>,
    /// Where the next page starts. Null on the last page.
    pub next: Option<String>,
}

impl Method for ArtefactsListParams {
    const NAME: &'static str = "artefacts.list";
    type Reply = ArtefactsListReply;
}

/// Asks for an address that shows one version of an HTML artefact.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct ArtefactOpenParams {
    pub artefact_id: String,
    /// The `position` of the version.
    pub position: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
pub struct ArtefactOpenReply {
    /// It is on the helper's second port and works once, within a minute. Scripts run in it if the artefact allows them
    /// now.
    pub address: String,
}

impl Method for ArtefactOpenParams {
    const NAME: &'static str = "artefact.open";
    type Reply = ArtefactOpenReply;
}

/// Stops the scripts of an HTML artefact in every version of it, or lets them run again.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct ArtefactSetScriptsParams {
    pub artefact_id: String,
    pub allowed: bool,
}

impl Method for ArtefactSetScriptsParams {
    const NAME: &'static str = "artefact.setScripts";
    type Reply = Done;
}

/// Keeps what the user filled in on an HTML artefact, what of it went to the chat, or both. One that is left out stays as it is.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct ArtefactSaveAnswersParams {
    pub artefact_id: String,
    #[ts(optional = nullable)]
    pub answers: Option<Answers>,
    #[ts(optional = nullable)]
    pub sent_answers: Option<Answers>,
}

impl Method for ArtefactSaveAnswersParams {
    const NAME: &'static str = "artefact.saveAnswers";
    type Reply = Done;
}

/// Asks for a page of the rows written after a change number, the oldest change first.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct ChangesSinceParams {
    pub change: i64,
    /// From 1 to 200. 200 when left out. A page can hold more, because one write is never split.
    #[ts(optional = nullable)]
    pub limit: Option<u32>,
}

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
pub struct ChangesSinceReply {
    /// The change number to ask from next time. The client now has everything up to it.
    pub change: i64,
    pub rows: Vec<Row>,
    /// The chats that were deleted meanwhile, as `gone` told of them.
    pub gone: Vec<Gone>,
    /// True when there are later changes to ask for now.
    pub more: bool,
}

impl Method for ChangesSinceParams {
    const NAME: &'static str = "changes.since";
    type Reply = ChangesSinceReply;
}

/// Looks for messages of the user and of the agents that have every word of a text. The last word may be the start of a
/// longer one. An empty text gives the last message of each chat.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct SearchFindParams {
    pub text: String,
    /// How many chats to give, from 1 to 10,000. 50 when left out.
    #[ts(optional = nullable)]
    pub limit: Option<u32>,
    /// Only the chats of this project.
    #[ts(optional = nullable)]
    pub project_id: Option<String>,
    /// Only what was said in this agent's part of a chat.
    #[ts(optional = nullable)]
    pub agent: Option<Agent>,
    /// Only the messages of the turns that started at this time or later.
    #[ts(optional = nullable)]
    pub since: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
pub struct SearchFindReply {
    /// The chats with a match, the newest hit first. Those that are archived are in it too.
    pub results: Vec<SearchResult>,
    /// How many chats match, with those that the limit leaves out.
    pub total: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
pub struct SearchResult {
    pub chat_id: String,
    /// How many of the chat's messages match.
    pub count: i64,
    /// The one that fits the text best.
    pub hit: SearchHit,
}

/// A message that matches.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
pub struct SearchHit {
    pub message_id: String,
    /// The message's place in the chat's thread.
    pub position: i64,
    pub role: Role,
    /// The agent of the segment that the message is in.
    pub agent: Agent,
    /// Set when a subagent wrote the message.
    pub subagent_id: Option<String>,
    /// When the message's turn started.
    pub at: i64,
    /// The words around the first matches, or the start of the message when the text is empty. Secrets are hidden.
    pub snippet: Vec<SnippetPiece>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
pub struct SnippetPiece {
    pub text: String,
    pub is_match: bool,
}

impl Method for SearchFindParams {
    const NAME: &'static str = "search.find";
    type Reply = SearchFindReply;
}

/// Asks for the saved layout of the panels.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct LayoutGetParams {}

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
pub struct LayoutGetReply {
    /// Null until one is saved.
    pub layout: Option<Layout>,
}

impl Method for LayoutGetParams {
    const NAME: &'static str = "layout.get";
    type Reply = LayoutGetReply;
}

/// Saves the layout of the panels, for every client.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct LayoutSetParams {
    pub layout: PanelLayout,
}

impl Method for LayoutSetParams {
    const NAME: &'static str = "layout.set";
    type Reply = Done;
}

/// Asks for the figures of every plan, and for what one chat has used.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct UsageGetParams {
    #[ts(optional = nullable)]
    pub chat_id: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
pub struct UsageGetReply {
    pub quota: Vec<QuotaMeter>,
    /// Null when no chat was asked for.
    pub chat: Option<ChatUsage>,
}

/// What a chat has used. The context figures are of its newest turn that has them.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
pub struct ChatUsage {
    pub context_used: Option<i64>,
    pub context_size: Option<i64>,
    /// One for each agent the chat has had, in order.
    pub tokens: Vec<AgentTokens>,
}

/// The tokens of one agent over a whole chat.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
pub struct AgentTokens {
    pub agent: Agent,
    /// What was read for the first time, with what was then written to the cache.
    pub input: i64,
    /// What came from the cache.
    pub cached: i64,
    pub output: i64,
}

impl Method for UsageGetParams {
    const NAME: &'static str = "usage.get";
    type Reply = UsageGetReply;
}

/// Asks for what the user has chosen, and for what counts now.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct SettingsGetParams {}

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
pub struct SettingsGetReply {
    pub settings: Settings,
    pub idle_minutes: Limit,
    pub live_limit: Limit,
    /// Null until the agents have been asked for their sessions.
    pub older_chats: Option<OlderChats>,
    pub backup: BackupState,
}

/// How far the reading of the chats from outside is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
pub struct OlderChats {
    /// Those that are chats now, and those that could not be read.
    pub done: u32,
    pub total: u32,
}

/// A limit that counts now.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, TS)]
pub struct Limit {
    pub value: f64,
    /// The environment variable that sets it, and that wins over the user's choice. Null when it is not set.
    pub variable: Option<&'static str>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
pub struct BackupState {
    pub folder: String,
    /// False when it is inside the data folder, where one disk failure takes both.
    pub is_elsewhere: bool,
    /// The environment variable that sets the folder, if one does.
    pub variable: Option<&'static str>,
    /// False when the folder is missing or its drive is gone. No backup is made then.
    pub is_there: bool,
    /// How much the backups take.
    pub bytes: u64,
    /// Null when the folder isn't there.
    pub free_bytes: Option<u64>,
    /// Null until the first backup.
    pub last_at: Option<i64>,
    /// Set when the last one failed.
    pub failed_at: Option<i64>,
    /// Why it failed. Null too when it was before the helper's last start.
    pub problem: Option<String>,
    /// One is made now, or as soon as the helper gets to it.
    pub is_running: bool,
}

/// Has the backups go to another folder, once it has passed the checks. It is made when it isn't there. The old one stays
/// as it is.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct BackupSetFolderParams {
    /// A Linux path or a Windows one, such as `D:\\jdesk`. Null for the folder inside the data folder.
    pub folder: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
pub struct BackupSetFolderReply {
    /// The folder that is no longer used. Null when it is the same one.
    pub old_folder: Option<String>,
}

impl Method for BackupSetFolderParams {
    const NAME: &'static str = "backup.setFolder";
    type Reply = BackupSetFolderReply;
}

/// Makes a backup now, also with the daily one off. The reply comes at once.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct BackupRunParams {}

impl Method for BackupRunParams {
    const NAME: &'static str = "backup.run";
    type Reply = Done;
}

/// Asks who else can open the backup folder, when it is on a Windows drive. Windows takes a moment to tell.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct BackupAccessParams {}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
pub struct BackupAccessReply {
    /// The other Windows accounts. Null when that can't be told.
    pub others: Option<Vec<String>>,
}

impl Method for BackupAccessParams {
    const NAME: &'static str = "backup.access";
    type Reply = BackupAccessReply;
}

/// Asks whether jdesk keeps running with no window open, as Windows has it. Only the installed copy answers it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct BackgroundGetParams {}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
pub struct BackgroundReply {
    /// Whether the Windows task is there.
    pub is_on: bool,
    /// Why the task doesn't do its work.
    pub problem: Option<String>,
}

impl Method for BackgroundGetParams {
    const NAME: &'static str = "background.get";
    type Reply = BackgroundReply;
}

/// Adds the Windows task or takes it away. It can take half a minute, until the task runs.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct BackgroundSetParams {
    pub is_on: bool,
}

impl Method for BackgroundSetParams {
    const NAME: &'static str = "background.set";
    type Reply = BackgroundReply;
}

impl Method for SettingsGetParams {
    const NAME: &'static str = "settings.get";
    type Reply = SettingsGetReply;
}

/// Replaces what the user has chosen. It counts at once.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct SettingsSetParams {
    pub settings: Settings,
}

impl Method for SettingsSetParams {
    const NAME: &'static str = "settings.set";
    type Reply = Done;
}

/// Asks for the MCP servers of a chat: the ones that its agent last started with, and the ones it has called.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct ChatServersParams {
    pub chat_id: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
pub struct ChatServersReply {
    pub servers: Vec<ChatServer>,
    /// How many turns the chat has, also those that called no server.
    pub turns: u32,
}

impl Method for ChatServersParams {
    const NAME: &'static str = "chat.servers";
    type Reply = ChatServersReply;
}

/// Says which chat the user is looking at, so no alert comes for it. It counts until the connection closes.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct ScreenSetParams {
    /// Null when no chat is on screen, and when the window does not have the focus.
    pub chat_id: Option<String>,
}

impl Method for ScreenSetParams {
    const NAME: &'static str = "screen.set";
    type Reply = Done;
}

/// Asks for the user's list of MCP servers.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct ServersListParams {}

#[derive(Clone, PartialEq, Eq, Serialize, TS)]
pub struct ServersListReply {
    /// In the order they were added. A secret has no text in it.
    pub servers: Vec<McpServer>,
}

impl Method for ServersListParams {
    const NAME: &'static str = "servers.list";
    type Reply = ServersListReply;
}

/// Adds a server, or replaces the one with the same ID. A chat gets it from its next start on.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct ServersSaveParams {
    pub server: McpServer,
}

impl Method for ServersSaveParams {
    const NAME: &'static str = "servers.save";
    type Reply = Done;
}

/// Takes a server off the list. One that is not there changes nothing.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct ServersRemoveParams {
    pub server_id: String,
}

impl Method for ServersRemoveParams {
    const NAME: &'static str = "servers.remove";
    type Reply = Done;
}

/// Asks for the MCP servers that the user has set up in the agents that are installed. It reads the agents' own files. No
/// address, command, header or variable is in the reply.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct ServersFoundParams {}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
pub struct ServersFoundReply {
    /// In the order of their names.
    pub servers: Vec<FoundServer>,
}

impl Method for ServersFoundParams {
    const NAME: &'static str = "servers.found";
    type Reply = ServersFoundReply;
}

/// Hands a server that an agent has to the agents that lack it, or stops that. It counts from a chat's next start on.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct ServersShareParams {
    pub server: String,
    /// An agent that has it. Two agents can have different servers of one name.
    pub agent: Agent,
    pub is_on: bool,
}

impl Method for ServersShareParams {
    const NAME: &'static str = "servers.share";
    type Reply = Done;
}

/// Asks for the images that the user has given to MCP servers.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct ServersImagesParams {}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
pub struct ServersImagesReply {
    pub images: Vec<ServerImage>,
}

/// An image that belongs to the name of a server, whether or not a server has that name now.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
pub struct ServerImage {
    pub server: String,
    /// The hash of its content file.
    pub hash: String,
}

impl Method for ServersImagesParams {
    const NAME: &'static str = "servers.images";
    type Reply = ServersImagesReply;
}

/// Gives the servers of this name an image that was uploaded, or takes theirs away.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct ServersSetImageParams {
    pub server: String,
    /// The hash of the upload. Null for no image.
    pub hash: Option<String>,
}

impl Method for ServersSetImageParams {
    const NAME: &'static str = "servers.setImage";
    type Reply = Done;
}

/// The reply of a method that has nothing to tell.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
pub struct Done {}

/// Asks which agents there are and what each one offers.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct AgentsListParams {}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
pub struct AgentsListReply {
    pub agents: Vec<AgentChoice>,
}

/// Why an agent can't be started. The commands are to run in a terminal.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum AgentProblem {
    NotInstalled {
        install_command: String,
    },
    TooOld {
        /// The oldest version that works.
        needed_version: String,
        update_command: String,
    },
    /// `node`, which runs the agent's adapter, is not on the `PATH`.
    NoNode,
    NoAdapter,
}

/// One agent. `options` and `commands` are those of its last session, and empty before the first one.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
pub struct AgentChoice {
    pub agent: Agent,
    /// False when the agent can't be started on this PC. `problem` then says why.
    pub is_available: bool,
    pub problem: Option<AgentProblem>,
    /// The name of the plan that the agent's account is on, such as `Claude Pro`. Null until the agent has told of it,
    /// and for an agent that never does.
    pub plan: Option<String>,
    /// The version of the agent itself, not of its adapter. Null when it is not known.
    pub version: Option<String>,
    /// The version that jdesk was tested with. Null unless the installed one is newer.
    pub tested_version: Option<String>,
    /// Whether its stored sign-in worked when it was last used. Null when it has not been used yet.
    pub is_signed_in: Option<bool>,
    /// What signs it in, to run in a terminal. Null for an agent that is not available.
    pub sign_in_command: Option<String>,
    pub options: SessionOptions,
    pub commands: Vec<SlashCommand>,
    /// The model of its last session, to offer for a new chat. Null before the first one, like `effort`.
    pub model: Option<String>,
    pub effort: Option<String>,
    /// The mode in which the agent asks before it acts. Null for an agent that is not available.
    pub mode: Option<String>,
}

impl Method for AgentsListParams {
    const NAME: &'static str = "agents.list";
    type Reply = AgentsListReply;
}

/// Has an agent open a session with no prompt, to see whether its sign-in works. `agents.list` then has the answer.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct AgentsCheckParams {
    pub agent: Agent,
}

impl Method for AgentsCheckParams {
    const NAME: &'static str = "agents.check";
    type Reply = Done;
}

/// Asks what a folder would make an agent run without asking.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct FolderInspectParams {
    /// A full path, or one that starts with `~`.
    pub folder: String,
    pub agent: Agent,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
pub struct FolderInspectReply {
    /// The full path.
    pub folder: String,
    /// A chat can start with nothing more to ask when there are none.
    pub runs: Vec<FolderRun>,
    /// Stands for exactly this list, and goes back in `folder.trust`.
    pub listed: String,
}

impl Method for FolderInspectParams {
    const NAME: &'static str = "folder.inspect";
    type Reply = FolderInspectReply;
}

/// Allows what a folder makes an agent run. It fails with `folder_changed` when the list is another one by now.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct FolderTrustParams {
    pub folder: String,
    pub agent: Agent,
    /// The `listed` that `folder.inspect` gave.
    pub listed: String,
}

impl Method for FolderTrustParams {
    const NAME: &'static str = "folder.trust";
    type Reply = Done;
}

/// Asks for the files in a folder, for the list that opens when `@` is typed.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct FolderFilesParams {
    pub folder: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
pub struct FolderFilesReply {
    /// Paths from the folder, with `/` between their parts. A git repo leaves out the files it ignores.
    pub files: Vec<String>,
    /// True when the folder has too many files to list them all.
    pub more: bool,
}

impl Method for FolderFilesParams {
    const NAME: &'static str = "folder.files";
    type Reply = FolderFilesReply;
}

/// Starts the agent of a new chat while the user types its first prompt. A `chat.start` with the same folder, agent and options
/// then uses it. It is ended when none comes. Send it again as the user goes on typing, and after a new choice.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct ChatPrepareParams {
    pub folder: String,
    pub agent: Agent,
    #[ts(optional = nullable)]
    pub model: Option<String>,
    #[ts(optional = nullable)]
    pub effort: Option<String>,
    #[ts(optional = nullable)]
    pub mode: Option<String>,
}

impl Method for ChatPrepareParams {
    const NAME: &'static str = "chat.prepare";
    type Reply = Done;
}

/// Starts the agent of a chat that sleeps while the user types a prompt. The chat goes to sleep again when none comes. Send
/// it again as the user goes on typing.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct ChatWakeParams {
    pub chat_id: String,
}

impl Method for ChatWakeParams {
    const NAME: &'static str = "chat.wake";
    type Reply = Done;
}

/// Makes a chat and sends its first prompt.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct ChatStartParams {
    /// The working folder: a full path, or one that starts with `~`.
    pub folder: String,
    pub agent: Agent,
    /// The agent's own choice when left out, like `effort`.
    #[ts(optional = nullable)]
    pub model: Option<String>,
    #[ts(optional = nullable)]
    pub effort: Option<String>,
    /// The mode in which the agent asks before it acts when left out.
    #[ts(optional = nullable)]
    pub mode: Option<String>,
    pub text: String,
    #[ts(optional = nullable)]
    pub attachments: Option<Vec<Attachment>>,
    /// The summary of a project that goes to the agent in front of the prompt.
    #[ts(optional = nullable)]
    pub summary_id: Option<String>,
    /// Makes a repeat safe: a second start with the same ID makes no chat, and gives the first one. See `chat.prompt`.
    #[ts(optional = nullable)]
    pub prompt_id: Option<String>,
}

/// The chat's rows have gone out in a `changed` before this.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
pub struct ChatStartReply {
    pub chat_id: String,
}

impl Method for ChatStartParams {
    const NAME: &'static str = "chat.start";
    type Reply = ChatStartReply;
}

/// Sends a prompt. It waits in the queue while a turn runs, unless it is for that turn, and it wakes a chat that sleeps.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct ChatPromptParams {
    pub chat_id: String,
    /// It may be empty for a prompt with an attachment.
    pub text: String,
    /// Files that `POST /content` took. The helper reads their type and size from the bytes.
    #[ts(optional = nullable)]
    pub attachments: Option<Vec<Attachment>>,
    /// A UUID that the client makes, which becomes the prompt's ID. The same prompt sent again with it changes nothing.
    #[ts(optional = nullable)]
    pub prompt_id: Option<String>,
    /// Hands the prompt to the turn that runs. It waits in the queue when the agent can't take it. The default is false.
    #[ts(optional = nullable)]
    pub into_turn: Option<bool>,
}

impl Method for ChatPromptParams {
    const NAME: &'static str = "chat.prompt";
    type Reply = Done;
}

/// The reply to `POST /content`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
pub struct ContentReply {
    /// The SHA-256 of the bytes, which names them from now on.
    pub hash: String,
}

/// Takes a waiting prompt out of the queue. With none left, the queue is no longer held.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct ChatRemovePromptParams {
    pub chat_id: String,
    pub prompt_id: String,
}

impl Method for ChatRemovePromptParams {
    const NAME: &'static str = "chat.removePrompt";
    type Reply = Done;
}

/// Sends the prompts that are held.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct ChatReleaseQueueParams {
    pub chat_id: String,
}

impl Method for ChatReleaseQueueParams {
    const NAME: &'static str = "chat.releaseQueue";
    type Reply = Done;
}

/// Cancels a turn. Naming it keeps a late cancel from hitting the turn that follows.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct ChatCancelParams {
    pub chat_id: String,
    /// The turn to cancel. Null cancels what a turn left running in the background.
    pub turn_id: Option<String>,
}

impl Method for ChatCancelParams {
    const NAME: &'static str = "chat.cancel";
    type Reply = Done;
}

/// Sets a chat's model, effort level or mode. A chat that sleeps gets it at its next start.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct ChatSetOptionParams {
    pub chat_id: String,
    pub option: OptionKind,
    /// The `value` of one of the choices that the chat's segment lists.
    pub value: String,
}

impl Method for ChatSetOptionParams {
    const NAME: &'static str = "chat.setOption";
    type Reply = Done;
}

/// Gives a chat a title of the user's own. Null goes back to the title that its agent gave it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct ChatRenameParams {
    pub chat_id: String,
    pub title: Option<String>,
}

impl Method for ChatRenameParams {
    const NAME: &'static str = "chat.rename";
    type Reply = Done;
}

/// Asks what a handover to another agent would send. Nothing is sent or changed.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct ChatPreviewHandoverParams {
    pub chat_id: String,
    /// The agent that goes on with the chat.
    pub agent: Agent,
    /// Its own choice when left out.
    #[ts(optional = nullable)]
    pub model: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
pub struct HandoverPreview {
    /// The chat's newest summary and the messages said last, with `[secret hidden]` in the place of each secret.
    pub text: String,
    /// How many secrets are hidden in it.
    pub hidden_count: usize,
    /// Stands for exactly this text and this agent, and goes back in `chat.handover`.
    pub preview_id: String,
}

impl Method for ChatPreviewHandoverParams {
    const NAME: &'static str = "chat.previewHandover";
    type Reply = HandoverPreview;
}

/// Hands a chat over to another agent. The text of the preview goes out in front of the next prompt. It fails with
/// `preview_changed` when the text is another one by now.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct ChatHandoverParams {
    pub chat_id: String,
    pub agent: Agent,
    #[ts(optional = nullable)]
    pub model: Option<String>,
    /// The `preview_id` that `chat.previewHandover` gave.
    pub preview_id: String,
}

impl Method for ChatHandoverParams {
    const NAME: &'static str = "chat.handover";
    type Reply = Done;
}

/// Archives a chat, or brings it back. An archived chat takes no prompt.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct ChatArchiveParams {
    pub chat_id: String,
    pub archived: bool,
}

impl Method for ChatArchiveParams {
    const NAME: &'static str = "chat.archive";
    type Reply = Done;
}

/// Deletes a chat for good, with the chats that its turns started. The agent's own session is left alone.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct ChatDeleteParams {
    pub chat_id: String,
}

impl Method for ChatDeleteParams {
    const NAME: &'static str = "chat.delete";
    type Reply = Done;
}

/// Has the summary model sum up a chat, from the chat's record. The reply comes at once, and the summary is a row once it is
/// written.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct SummaryWriteParams {
    pub chat_id: String,
}

impl Method for SummaryWriteParams {
    const NAME: &'static str = "summary.write";
    type Reply = Done;
}

/// Asks which summaries are being written.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct SummaryWorkParams {}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, TS)]
pub struct SummaryWorkReply {
    /// The one that is written now and the ones that wait for it, in order.
    pub chats: Vec<ChatToSumUp>,
    /// The chats whose last summary was not written, since the helper started.
    pub failed: Vec<FailedSummary>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
pub struct ChatToSumUp {
    pub chat_id: String,
    pub asked_at: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
pub struct FailedSummary {
    pub chat_id: String,
    pub reason: String,
}

impl Method for SummaryWorkParams {
    const NAME: &'static str = "summary.work";
    type Reply = SummaryWorkReply;
}

/// Asks for the summary of a project. With the automatic summaries on, one that is old is made again in the background.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct ProjectSummaryParams {
    pub project_id: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
pub struct ProjectSummaryReply {
    /// Null until there is one.
    pub summary: Option<ProjectSummary>,
    /// How many chats of the project have turns that the summary doesn't cover.
    pub uncovered_chats: u32,
    /// When a new one was asked for, while it is not written yet.
    pub asked_at: Option<i64>,
    /// What went wrong the last time, since the helper started.
    pub problem: Option<String>,
}

impl Method for ProjectSummaryParams {
    const NAME: &'static str = "project.summary";
    type Reply = ProjectSummaryReply;
}

/// Asks what `project.updateSummary` would take. Nothing is sent to a model.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct ProjectUpdateCostParams {
    pub project_id: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
pub struct ProjectUpdateCostReply {
    /// The chats that are summed up first.
    pub chats: u32,
    /// The turns of the summary model, for those chats and for the project.
    pub turns: u32,
}

impl Method for ProjectUpdateCostParams {
    const NAME: &'static str = "project.updateCost";
    type Reply = ProjectUpdateCostReply;
}

/// Sums up each chat of the project with a turn since its last summary, and then makes the project's summary again. The
/// reply comes at once.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct ProjectUpdateSummaryParams {
    pub project_id: String,
}

impl Method for ProjectUpdateSummaryParams {
    const NAME: &'static str = "project.updateSummary";
    type Reply = Done;
}

/// Records that the user has seen the chat up to a change number. A lower number than before changes nothing.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct ChatSeenParams {
    pub chat_id: String,
    pub change: i64,
}

impl Method for ChatSeenParams {
    const NAME: &'static str = "chat.seen";
    type Reply = Done;
}

/// Answers an approval. The first answer wins, and a later one gets `already_answered`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct ApprovalAnswerParams {
    /// The ID of the approval's row.
    pub id: String,
    /// The `optionId` of one of its options.
    pub option_id: String,
}

impl Method for ApprovalAnswerParams {
    const NAME: &'static str = "approval.answer";
    type Reply = Done;
}

/// Answers a question, in the same way.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct QuestionAnswerParams {
    /// The ID of the question's row.
    pub id: String,
    pub answer: QuestionAnswer,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(tag = "action", rename_all = "snake_case")]
pub enum QuestionAnswer {
    /// The values of the question's form, by field.
    Accept { content: Map<String, Value> },
    /// The turn goes on without an answer.
    Decline,
}

impl Method for QuestionAnswerParams {
    const NAME: &'static str = "question.answer";
    type Reply = Done;
}

/// Asks each agent for the sessions that jdesk did not start. Their rows go out before the reply. The helper also does it
/// by itself, when a client opens the chat list and the last time was over an hour ago.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct OutsideRefreshParams {}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
pub struct OutsideRefreshReply {
    /// The agents that did not answer.
    pub failed: Vec<Agent>,
}

impl Method for OutsideRefreshParams {
    const NAME: &'static str = "outside.refresh";
    type Reply = OutsideRefreshReply;
}

/// Brings a session from outside in as a chat, or brings in what is new in it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct OutsideReadParams {
    /// The ID of the session's row.
    pub id: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
pub struct OutsideReadReply {
    pub chat_id: String,
}

impl Method for OutsideReadParams {
    const NAME: &'static str = "outside.read";
    type Reply = OutsideReadReply;
}

/// Keeps one chat from outside in step with its session until the connection closes. Each connection follows one chat.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct OutsideFollowParams {
    /// Null follows no chat.
    pub chat_id: Option<String>,
}

impl Method for OutsideFollowParams {
    const NAME: &'static str = "outside.follow";
    type Reply = Done;
}

/// Archives a session from outside that is not a chat yet. It becomes a chat with nothing in it, and is read when that is
/// opened.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct OutsideArchiveParams {
    /// The ID of the session's row.
    pub id: String,
}

impl Method for OutsideArchiveParams {
    const NAME: &'static str = "outside.archive";
    type Reply = Done;
}

/// Goes on with a chat from outside in a copy of its session, which jdesk runs.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct OutsideForkParams {
    pub chat_id: String,
}

impl Method for OutsideForkParams {
    const NAME: &'static str = "outside.fork";
    type Reply = Done;
}

/// Asks whether the program that has the chat's session open can be closed from here.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct OutsideHolderParams {
    pub chat_id: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
pub struct OutsideHolderReply {
    /// Names the program for `outside.close`. Null for one that can't be closed: it works, a terminal shows it, or nothing
    /// tells.
    pub closable: Option<String>,
}

impl Method for OutsideHolderParams {
    const NAME: &'static str = "outside.holder";
    type Reply = OutsideHolderReply;
}

/// Closes the program that has the chat's session open, when it still can be closed. The session is free after it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct OutsideCloseParams {
    pub chat_id: String,
    /// What `outside.holder` named. Another program is never closed.
    pub holder: String,
}

impl Method for OutsideCloseParams {
    const NAME: &'static str = "outside.close";
    type Reply = Done;
}

/// Asks what the user has set up in each agent. It reads the agents' own files and changes nothing. No text of them is in
/// the reply, and neither is a header or a variable of a server.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct SetupGetParams {}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
pub struct SetupGetReply {
    /// The agents that are installed.
    pub agents: Vec<AgentSetup>,
}

/// What every chat with the agent starts with. What a chat's folder adds is not in it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
pub struct AgentSetup {
    pub agent: Agent,
    pub instructions: Instructions,
    /// The names of the user's own skills, in order.
    pub skills: Vec<String>,
    pub servers: Vec<SetupServer>,
}

/// The file with the user's own instructions.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
pub struct Instructions {
    /// It starts with `~`. For a file that is missing, where it would be.
    pub path: String,
    pub state: InstructionsState,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum InstructionsState {
    /// It says the same as that of the first agent that has one.
    Ok,
    Differs,
    Missing,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
pub struct SetupServer {
    pub name: String,
    pub from: ServerSource,
    /// Whether jdesk hands it over with a token. It is false for a server of the agent's own, where nothing looks for one.
    pub has_token: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum ServerSource {
    /// The agent's own config names it.
    Agent,
    /// jdesk hands it over when a chat starts.
    Jdesk,
}

impl Method for SetupGetParams {
    const NAME: &'static str = "setup.get";
    type Reply = SetupGetReply;
}

/// Puts what went wrong in a page in the helper's log. Lines over the limit of a minute are left out.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct PageLogParams {
    pub source: PageSource,
    pub lines: Vec<PageLine>,
}

impl Method for PageLogParams {
    const NAME: &'static str = "page.log";
    type Reply = Done;
}

/// Asks for a text about this jdesk with its logs, for someone who looks into a problem. It names no chat and no folder. It
/// can take half a minute, because Windows is asked too.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct ReportGetParams {
    pub source: PageSource,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
pub struct ReportGetReply {
    pub text: String,
}

impl Method for ReportGetParams {
    const NAME: &'static str = "report.get";
    type Reply = ReportGetReply;
}
