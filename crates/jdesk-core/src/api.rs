//! The messages of the API: JSON-RPC 2.0 over one WebSocket.
//!
//! These types are the source of the interface's TypeScript types. `pnpm types` writes them.

use serde::{Deserialize, Serialize};
use serde_json::Value;
use ts_rs::TS;

use crate::record::{Chat, Row};

/// Goes up when a message or a row changes in a way that breaks an older interface.
pub const API_VERSION: u32 = 2;

/// The parameters of one method, which name the method and the reply it gets.
pub trait Method {
    const NAME: &'static str;
    type Reply;
}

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

/// A chat was rebuilt or deleted. The client drops the rows it holds of the chat, except the chat's own row
/// and its queued prompts, and then asks for `chat.history` again. It does the same when `changes.since`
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
}

impl Method for HelloParams {
    const NAME: &'static str = "hello";
    type Reply = HelloReply;
}

/// Asks for a page of the chats that are not archived, the latest activity first.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct ChatsListParams {
    /// The `next` of the page before. Leave it out for the first page.
    #[ts(optional = nullable)]
    pub before: Option<ChatPlace>,
    /// From 1 to 200. 50 when left out.
    #[ts(optional = nullable)]
    pub limit: Option<u32>,
}

/// A chat's place in the list.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct ChatPlace {
    pub last_activity_at: i64,
    pub id: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
pub struct ChatsListReply {
    /// The change number of the snapshot the page was read from.
    pub change: i64,
    pub chats: Vec<Chat>,
    /// What each chat's state is read from: its newest segment, its newest turn with that turn's segment,
    /// and its approvals and questions that wait for an answer.
    pub related: Vec<Row>,
    /// Where the next page starts. Null on the last page.
    pub next: Option<ChatPlace>,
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
    /// The `next` of the page before: only rows at a lower position. Leave it out for the newest page.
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
    /// Messages, tool calls, approvals and questions, by position with the newest first.
    pub rows: Vec<Row>,
    /// The turns that `rows` belong to, with their segments, subagents and usage.
    /// A turn that spans two pages comes with both.
    pub related: Vec<Row>,
    /// Where the next page starts. Null once the start of the chat is reached.
    pub next: Option<i64>,
}

impl Method for ChatHistoryParams {
    const NAME: &'static str = "chat.history";
    type Reply = ChatHistoryReply;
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
    /// True when there are later changes to ask for now.
    pub more: bool,
}

impl Method for ChangesSinceParams {
    const NAME: &'static str = "changes.since";
    type Reply = ChangesSinceReply;
}
