//! One client on the WebSocket: its first `hello`, its requests, and the helper's own messages to it.

use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use axum::extract::ws::{CloseFrame, Message, WebSocket, close_code};
use jdesk_core::api::{
    API_VERSION, ArtefactOpenParams, ArtefactSaveAnswersParams, ArtefactSetScriptsParams,
    ArtefactsListParams, BackgroundGetParams, BackgroundSetParams, BackupAccessParams,
    BackupRunParams, BackupSetFolderParams, ChangesSinceParams, ChatArtefactsParams,
    ChatChangesParams, ChatHistoryParams, ChatHistoryReply, ChatServersParams, ChatSubagentsParams,
    ChatsListParams, Done, ErrorBody, ErrorCode, ErrorData, ErrorMessage, HelloParams, HelloReply,
    HelperEvent, HelperMessage, LayoutGetParams, LayoutGetReply, LayoutSetParams, METHODS, Method,
    OutsideFollowParams, PageLogParams, ProjectSummaryParams, ProjectUpdateCostParams, Protocol,
    ReplyMessage, ReportGetParams, ReportGetReply, RequestID, RequestMessage, ScreenSetParams,
    SearchFindParams, ServersFoundParams, ServersImagesParams, ServersListParams,
    ServersRemoveParams, ServersSaveParams, ServersSetImageParams, ServersShareParams,
    SettingsGetParams, SettingsSetParams, SummaryWorkParams, UsageGetParams, UsageGetReply,
};
use jdesk_core::page_log::{PAGE_LINES_A_MINUTE, check_page_lines};
use jdesk_core::record::{Layout, Patch, Table};
use jdesk_store::{ListPlace, SearchScope};
use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::{Map, Value, json};
use tokio::sync::broadcast::Receiver;
use tokio::sync::broadcast::error::{RecvError, TryRecvError};
use tokio::task::JoinSet;
use tokio::time::{Instant, interval_at};

use super::Api;
use super::artefacts;
use super::background;
use super::chats;
use super::servers;
use super::settings;
use super::sign_in::Session;
use crate::chats::Following;
use crate::clock;
use crate::error::HelperError;
use crate::slow;
use crate::windows::OnScreen;

/// What the requests of one client share.
struct Client {
    /// The sign-ins that its cookies belong to.
    sessions: Vec<Session>,
    /// The chat from outside that the client has on screen.
    followed: Mutex<Newest<Following>>,
    /// The chat that the user looks at.
    looked_at: Mutex<Newest<OnScreen>>,
    page_lines: Mutex<PageAllowance>,
}

/// How many lines of the page still go in the log in the minute that started at `since`.
struct PageAllowance {
    since: Instant,
    left: usize,
}

impl PageAllowance {
    fn new() -> PageAllowance {
        PageAllowance {
            since: Instant::now(),
            left: PAGE_LINES_A_MINUTE,
        }
    }

    /// How many of these lines may go in.
    fn take(&mut self, asked: usize) -> usize {
        if self.since.elapsed() >= MINUTE {
            *self = PageAllowance::new();
        }
        let taken = asked.min(self.left);
        self.left -= taken;
        taken
    }
}

/// What the newest request of its kind chose. It ends when it is dropped.
struct Newest<Chosen> {
    /// The number of that request. Requests run at the same time, so an older one may come later.
    request: u64,
    chosen: Option<Chosen>,
}

impl<Chosen> Default for Newest<Chosen> {
    fn default() -> Newest<Chosen> {
        Newest {
            request: 0,
            chosen: None,
        }
    }
}

/// Puts what `choose` gives in the place of the last choice, unless a later request has chosen already.
fn replace<Chosen>(
    newest: &Mutex<Newest<Chosen>>,
    request: u64,
    choose: impl FnOnce() -> Option<Chosen>,
) {
    let mut newest = newest.lock().unwrap_or_else(PoisonError::into_inner);
    if request > newest.request {
        newest.request = request;
        newest.chosen = choose();
    }
}

const MINUTE: Duration = Duration::from_secs(60);
const HEARTBEAT_EVERY: Duration = Duration::from_secs(5);
/// How many requests of one client run at the same time. One more waits.
const MOST_REQUESTS: usize = 32;
const LARGEST_PAGE: u32 = 200;
/// A search is asked again with a higher limit to see more of it, so it has room for every chat.
const MOST_FOUND_CHATS: u32 = 10_000;
pub(super) const USUAL_PAGE: u32 = 50;

pub(super) struct ApiError {
    code: ErrorCode,
    message: String,
}

impl ApiError {
    pub(super) fn new(code: ErrorCode, message: impl Into<String>) -> ApiError {
        ApiError {
            code,
            message: message.into(),
        }
    }
}

/// Serves the client until either side closes the socket. `sessions` are the ones its cookies belong to.
///
/// Each request runs on a task of its own, so a slow one holds up no other, no event and no heartbeat.
pub async fn talk(mut socket: WebSocket, api: Arc<Api>, sessions: Vec<Session>) {
    let Some(mut events) = greet(&mut socket, &api, &sessions).await else {
        return;
    };
    let client = Arc::new(Client {
        sessions,
        followed: Mutex::default(),
        looked_at: Mutex::default(),
        page_lines: Mutex::new(PageAllowance::new()),
    });
    let mut request_number = 0;
    let mut requests = JoinSet::new();
    let mut heartbeat = interval_at(Instant::now() + HEARTBEAT_EVERY, HEARTBEAT_EVERY);
    loop {
        let has_room = requests.len() < MOST_REQUESTS;
        let text = tokio::select! {
            received = socket.recv(), if has_room => match received {
                Some(Ok(Message::Text(text))) => {
                    let (api, client) = (Arc::clone(&api), Arc::clone(&client));
                    request_number += 1;
                    requests.spawn(async move { answer(&api, &client, request_number, &text).await });
                    continue;
                }
                Some(Ok(Message::Close(_)) | Err(_)) | None => break,
                Some(Ok(Message::Binary(_) | Message::Ping(_) | Message::Pong(_))) => continue,
            },
            Some(answered) = requests.join_next() => {
                // What the request changed goes first, so the client has the rows that the reply is about.
                if send_waiting(&mut socket, &mut events).await.is_err() {
                    break;
                }
                match answered {
                    Ok(reply) => reply,
                    // It has panicked. A client that waits for the reply learns of it when the socket closes.
                    Err(_) => break,
                }
            }
            event = events.recv() => match event {
                Ok(message) => to_text(message.as_ref()),
                Err(RecvError::Lagged(_)) => to_text(&HelperMessage::new(HelperEvent::Behind)),
                Err(RecvError::Closed) => break,
            },
            _ = heartbeat.tick() => to_text(&HelperMessage::new(HelperEvent::Heartbeat)),
        };
        if socket.send(Message::text(text)).await.is_err() {
            break;
        }
    }
    // What the client asked for stands when it goes.
    requests.detach_all();
}

/// Sends the events that are there now, without waiting for another.
async fn send_waiting(
    socket: &mut WebSocket,
    events: &mut Receiver<Arc<HelperMessage>>,
) -> Result<(), axum::Error> {
    loop {
        let text = match events.try_recv() {
            Ok(message) => to_text(message.as_ref()),
            Err(TryRecvError::Lagged(_)) => to_text(&HelperMessage::new(HelperEvent::Behind)),
            // The main loop sees a closed channel too.
            Err(TryRecvError::Empty | TryRecvError::Closed) => return Ok(()),
        };
        socket.send(Message::text(text)).await?;
    }
}

/// Takes the first message, which must be a `hello` in this version. Anything else closes the socket.
/// Returns the events that follow the change number in the reply.
async fn greet(
    socket: &mut WebSocket,
    api: &Api,
    sessions: &[Session],
) -> Option<Receiver<Arc<HelperMessage>>> {
    let text = loop {
        match socket.recv().await?.ok()? {
            Message::Text(text) => break text,
            Message::Close(_) => return None,
            Message::Binary(_) | Message::Ping(_) | Message::Pong(_) => {}
        }
    };

    let refusal = match read_request(&text) {
        Err(error) => error_text(None, error),
        Ok(request) if request.method != HelloParams::NAME => {
            let error = ApiError::new(ErrorCode::HelloFirst, "the first message must be `hello`");
            error_text(Some(request.id), error)
        }
        Ok(request) => {
            // Before the change number is read, so no write can fall between the two.
            let events = api.writer.subscribe();
            match call(api, sessions, &request).await {
                Ok(result) => {
                    let reply = reply_text(request.id, result);
                    socket.send(Message::text(reply)).await.ok()?;
                    return Some(events);
                }
                Err(error) => error_text(Some(request.id), error),
            }
        }
    };
    socket.send(Message::text(refusal)).await.ok()?;
    let close = CloseFrame {
        code: close_code::POLICY,
        reason: "hello was refused".into(),
    };
    socket.send(Message::Close(Some(close))).await.ok()?;
    None
}

/// Carries out one request and returns the text of its reply.
async fn answer(api: &Api, client: &Client, number: u64, text: &str) -> String {
    let request = match read_request(text) {
        Ok(request) => request,
        Err(error) => return error_text(None, error),
    };
    let answered = match request.method.as_str() {
        OutsideFollowParams::NAME => follow(api, client, number, &request),
        ScreenSetParams::NAME => set_screen(api, client, number, &request),
        PageLogParams::NAME => log_page_lines(api, client, &request),
        method => {
            let work = call(api, &client.sessions, &request);
            // Any other text can hold anything, and has its answer at once.
            if METHODS.contains(&method) {
                slow::measure(&api.log, method, work).await
            } else {
                work.await
            }
        }
    };
    match answered {
        Ok(result) => reply_text(request.id, result),
        Err(error) => error_text(Some(request.id), error),
    }
}

/// Follows another chat, or none, unless a later request has said so already.
fn follow(
    api: &Api,
    client: &Client,
    number: u64,
    request: &RequestMessage,
) -> Result<Value, ApiError> {
    let OutsideFollowParams { chat_id } = params(request)?;
    replace(&client.followed, number, || {
        chat_id.map(|id| api.chats.follow_outside(id))
    });
    result::<OutsideFollowParams>(api, &Done {})
}

fn set_screen(
    api: &Api,
    client: &Client,
    number: u64,
    request: &RequestMessage,
) -> Result<Value, ApiError> {
    let ScreenSetParams { chat_id } = params(request)?;
    replace(&client.looked_at, number, || {
        chat_id.map(|id| api.windows.show_on_screen(id))
    });
    result::<ScreenSetParams>(api, &Done {})
}

fn log_page_lines(api: &Api, client: &Client, request: &RequestMessage) -> Result<Value, ApiError> {
    let PageLogParams { source, lines } = params(request)?;
    let checked = source
        .check()
        .and_then(|()| check_page_lines(&lines, &METHODS));
    checked.map_err(|error| ApiError::new(ErrorCode::BadParams, error.to_string()))?;
    let mut allowance = client
        .page_lines
        .lock()
        .unwrap_or_else(PoisonError::into_inner);
    let taken = allowance.take(lines.len());
    for line in &lines[..taken] {
        let load = if line.is_slow_moment() {
            format!(". {}", slow::load_text())
        } else {
            String::new()
        };
        let at = clock::text_of(line.at);
        api.log.warn(&format!("page {line}{load} ({at}, {source})"));
    }
    result::<PageLogParams>(api, &Done {})
}

fn read_request(text: &str) -> Result<RequestMessage, ApiError> {
    serde_json::from_str(text)
        .map_err(|error| ApiError::new(ErrorCode::BadRequest, error.to_string()))
}

async fn call(
    api: &Api,
    sessions: &[Session],
    request: &RequestMessage,
) -> Result<Value, ApiError> {
    if !METHODS.contains(&request.method.as_str()) {
        return Err(unknown_method(&request.method));
    }
    match request.method.as_str() {
        HelloParams::NAME => {
            let reply = hello(api, sessions, params(request)?).await?;
            result::<HelloParams>(api, &reply)
        }
        ChatsListParams::NAME => {
            let params: ChatsListParams = params(request)?;
            let limit = page_size(params.limit, USUAL_PAGE)?;
            let after = list_place(params.after.as_deref())?;
            if after.is_none() {
                api.chats.list_outside_if_old();
            }
            let hidden_folder = api.hidden_folder.clone();
            let read = api
                .readers
                .read(move |reader| reader.chats(after.as_ref(), limit, hidden_folder.as_deref()));
            let reply = read.await.map_err(|error| failed(api, &error))?;
            result::<ChatsListParams>(api, &reply)
        }
        ChatHistoryParams::NAME => {
            let reply = chat_history(api, params(request)?).await?;
            result::<ChatHistoryParams>(api, &reply)
        }
        ChatChangesParams::NAME => {
            let ChatChangesParams { chat_id } = params(request)?;
            let read = api
                .readers
                .read(move |reader| reader.chat_changes(&chat_id));
            let changes = read.await.map_err(|error| failed(api, &error))?;
            result::<ChatChangesParams>(api, &changes.ok_or_else(unknown_chat)?)
        }
        ChatSubagentsParams::NAME => {
            let ChatSubagentsParams { chat_id } = params(request)?;
            let read = api
                .readers
                .read(move |reader| reader.chat_subagents(&chat_id));
            let subagents = read.await.map_err(|error| failed(api, &error))?;
            result::<ChatSubagentsParams>(api, &subagents.ok_or_else(unknown_chat)?)
        }
        ChatArtefactsParams::NAME
        | ArtefactsListParams::NAME
        | ArtefactOpenParams::NAME
        | ArtefactSetScriptsParams::NAME
        | ArtefactSaveAnswersParams::NAME => artefacts::call(api, request).await,
        ChangesSinceParams::NAME => {
            let params: ChangesSinceParams = params(request)?;
            let limit = page_size(params.limit, LARGEST_PAGE)?;
            let read = api
                .readers
                .read(move |reader| reader.changes(params.change, limit));
            let reply = read.await.map_err(|error| failed(api, &error))?;
            result::<ChangesSinceParams>(api, &reply)
        }
        ChatServersParams::NAME => {
            let ChatServersParams { chat_id } = params(request)?;
            let servers = api.chats.servers(&chat_id).await;
            let servers = servers.map_err(|error| failed(api, &error))?;
            let servers = servers.ok_or_else(unknown_chat)?;
            result::<ChatServersParams>(api, &servers)
        }
        SummaryWorkParams::NAME => {
            let SummaryWorkParams {} = params(request)?;
            result::<SummaryWorkParams>(api, &api.chats.summary_work())
        }
        ProjectSummaryParams::NAME => {
            let ProjectSummaryParams { project_id } = params(request)?;
            let reply = api.chats.project_summary(&project_id).await;
            let reply = reply.map_err(|error| failed(api, &error))?;
            result::<ProjectSummaryParams>(api, &reply)
        }
        ProjectUpdateCostParams::NAME => {
            let ProjectUpdateCostParams { project_id } = params(request)?;
            let reply = api.chats.project_update_cost(&project_id).await;
            let reply = reply.map_err(|error| failed(api, &error))?;
            result::<ProjectUpdateCostParams>(api, &reply)
        }
        SearchFindParams::NAME => {
            let SearchFindParams {
                text,
                limit,
                project_id,
                agent,
                since,
            } = params(request)?;
            let limit = checked_limit(limit, USUAL_PAGE, MOST_FOUND_CHATS)?;
            let scope = SearchScope {
                hidden_folder: api.hidden_folder.clone(),
                project_id,
                agent,
                since,
            };
            let read = api
                .readers
                .read(move |reader| reader.find_text(&text, limit, &scope));
            let reply = read.await.map_err(|error| failed(api, &error))?;
            result::<SearchFindParams>(api, &reply)
        }
        UsageGetParams::NAME => {
            let reply = usage(api, params(request)?).await?;
            result::<UsageGetParams>(api, &reply)
        }
        ServersListParams::NAME
        | ServersSaveParams::NAME
        | ServersRemoveParams::NAME
        | ServersFoundParams::NAME
        | ServersShareParams::NAME
        | ServersImagesParams::NAME
        | ServersSetImageParams::NAME => servers::call(api, request).await,
        SettingsGetParams::NAME
        | SettingsSetParams::NAME
        | BackupSetFolderParams::NAME
        | BackupRunParams::NAME
        | BackupAccessParams::NAME => settings::call(api, request).await,
        BackgroundGetParams::NAME | BackgroundSetParams::NAME => {
            background::call(api, request).await
        }
        ReportGetParams::NAME => {
            let ReportGetParams { source } = params(request)?;
            source
                .check()
                .map_err(|error| ApiError::new(ErrorCode::BadParams, error.to_string()))?;
            let text = api.report(Some(source)).await;
            result::<ReportGetParams>(api, &ReportGetReply { text })
        }
        LayoutGetParams::NAME => {
            let LayoutGetParams {} = params(request)?;
            let read = api.readers.read(|reader| reader.layout()).await;
            let layout = read.map_err(|error| failed(api, &error))?;
            result::<LayoutGetParams>(api, &LayoutGetReply { layout })
        }
        LayoutSetParams::NAME => {
            let LayoutSetParams { layout } = params(request)?;
            let row = Patch {
                table: Table::Layout,
                id: Layout::ID.to_string(),
                fields: Map::from_iter([("layout".to_string(), json!(layout))]),
            };
            let written = api.writer.write(vec![row]).await;
            written.map_err(|error| failed(api, &error))?;
            result::<LayoutSetParams>(api, &Done {})
        }
        _ => chats::call(api, request).await,
    }
}

async fn hello(
    api: &Api,
    sessions: &[Session],
    params: HelloParams,
) -> Result<HelloReply, ApiError> {
    if params.api_version != API_VERSION {
        return Err(ApiError::new(
            ErrorCode::WrongVersion,
            format!(
                "this client speaks version {} of the API, and the helper speaks version {API_VERSION}",
                params.api_version
            ),
        ));
    }
    let page_secret = params.page_secret.unwrap_or_default();
    if !sessions
        .iter()
        .any(|session| session.has_page_secret(&page_secret))
    {
        return Err(ApiError::new(
            ErrorCode::NotSignedIn,
            "this page is not signed in. Run `jdesk open` for a start address",
        ));
    }
    let change = api
        .readers
        .read(|reader| reader.change())
        .await
        .map_err(|error| failed(api, &error))?;
    Ok(HelloReply {
        api_version: API_VERSION,
        version: env!("JDESK_VERSION").to_string(),
        run_id: api.run_id.clone(),
        change,
        methods: methods(api),
    })
}

/// The methods that this helper answers. The background is a matter of the installed copy.
fn methods(api: &Api) -> Vec<String> {
    let is_background =
        |name: &str| [BackgroundGetParams::NAME, BackgroundSetParams::NAME].contains(&name);
    let answered = METHODS
        .into_iter()
        .filter(|name| api.settings.installed.is_some() || !is_background(name));
    answered.map(str::to_string).collect()
}

async fn chat_history(api: &Api, params: ChatHistoryParams) -> Result<ChatHistoryReply, ApiError> {
    let limit = page_size(params.limit, USUAL_PAGE)?;
    api.readers
        .read(move |reader| reader.history(&params.chat_id, params.before, limit))
        .await
        .map_err(|error| failed(api, &error))?
        .ok_or_else(unknown_chat)
}

async fn usage(api: &Api, params: UsageGetParams) -> Result<UsageGetReply, ApiError> {
    api.chats.refresh_plans();
    let quota = api.readers.read(|reader| reader.quota()).await;
    let quota = quota.map_err(|error| failed(api, &error))?;
    let Some(chat_id) = params.chat_id else {
        return Ok(UsageGetReply { quota, chat: None });
    };
    let chat = api
        .readers
        .read(move |reader| reader.chat_usage(&chat_id))
        .await
        .map_err(|error| failed(api, &error))?
        .ok_or_else(unknown_chat)?;
    Ok(UsageGetReply {
        quota,
        chat: Some(chat),
    })
}

pub(super) fn unknown_method(method: &str) -> ApiError {
    ApiError::new(
        ErrorCode::UnknownMethod,
        format!("there is no method {method:?}"),
    )
}

pub(super) fn unknown_chat() -> ApiError {
    ApiError::new(ErrorCode::UnknownChat, "there is no such chat")
}

/// Reads a method's parameters. A request with none is the same as one with an empty object.
pub(super) fn params<Params: DeserializeOwned>(
    request: &RequestMessage,
) -> Result<Params, ApiError> {
    let params = match &request.params {
        Value::Null => json!({}),
        params => params.clone(),
    };
    serde_json::from_value(params)
        .map_err(|error| ApiError::new(ErrorCode::BadParams, error.to_string()))
}

/// Reads the place that a page starts after. `None` for the first page.
pub(super) fn list_place(cursor: Option<&str>) -> Result<Option<ListPlace>, ApiError> {
    let Some(cursor) = cursor else {
        return Ok(None);
    };
    match ListPlace::from_cursor(cursor) {
        Some(place) => Ok(Some(place)),
        None => Err(ApiError::new(
            ErrorCode::BadParams,
            "`after` is not the `next` of a page",
        )),
    }
}

pub(super) fn page_size(asked: Option<u32>, usual: u32) -> Result<u32, ApiError> {
    checked_limit(asked, usual, LARGEST_PAGE)
}

fn checked_limit(asked: Option<u32>, usual: u32, most: u32) -> Result<u32, ApiError> {
    let limit = asked.unwrap_or(usual);
    if (1..=most).contains(&limit) {
        return Ok(limit);
    }
    Err(ApiError::new(
        ErrorCode::BadParams,
        format!("limit is {limit}, but it must be from 1 to {most}"),
    ))
}

/// Naming the method ties the reply's type to it.
pub(super) fn result<Params: Method>(api: &Api, reply: &Params::Reply) -> Result<Value, ApiError>
where
    Params::Reply: Serialize,
{
    serde_json::to_value(reply).map_err(|error| failed(api, &HelperError::Protocol(error)))
}

/// Logs a failure of the helper itself. The client learns only that it failed.
pub(super) fn failed(api: &Api, error: &HelperError) -> ApiError {
    api.log.failure("a request failed", &error);
    ApiError::new(
        ErrorCode::Internal,
        "the helper failed. Its log has the reason",
    )
}

fn reply_text(id: RequestID, result: Value) -> String {
    to_text(&ReplyMessage {
        jsonrpc: Protocol::JSONRPC2,
        id,
        result,
    })
}

fn error_text(id: Option<RequestID>, error: ApiError) -> String {
    to_text(&ErrorMessage {
        jsonrpc: Protocol::JSONRPC2,
        id,
        error: ErrorBody {
            code: number(error.code),
            message: error.message,
            data: ErrorData { code: error.code },
        },
    })
}

/// Turning a message into JSON fails only for a map whose keys are not text, and no message has one.
fn to_text(message: &impl Serialize) -> String {
    serde_json::to_string(message).unwrap_or_default()
}

/// The JSON-RPC number for an error. Its own reasons all share the first number JSON-RPC leaves free.
fn number(code: ErrorCode) -> i32 {
    match code {
        ErrorCode::BadRequest => -32600,
        ErrorCode::UnknownMethod => -32601,
        ErrorCode::BadParams => -32602,
        ErrorCode::Internal => -32603,
        ErrorCode::HelloFirst
        | ErrorCode::WrongVersion
        | ErrorCode::NotSignedIn
        | ErrorCode::UnknownChat
        | ErrorCode::UnknownRequest
        | ErrorCode::AgentUnavailable
        | ErrorCode::AgentNotReady
        | ErrorCode::OptionRefused
        | ErrorCode::AgentFailed
        | ErrorCode::FolderMissing
        | ErrorCode::FolderNotTrusted
        | ErrorCode::FolderChanged
        | ErrorCode::ContentMissing
        | ErrorCode::UnknownArtefact
        | ErrorCode::LiveLimit
        | ErrorCode::LowMemory
        | ErrorCode::NotRunning
        | ErrorCode::AlreadyAnswered
        | ErrorCode::NotQueued
        | ErrorCode::PreviewChanged
        | ErrorCode::TurnRunning
        | ErrorCode::SessionGone
        | ErrorCode::OpenElsewhere
        | ErrorCode::NotClosed
        | ErrorCode::SummariesOff
        | ErrorCode::NothingSaid
        | ErrorCode::BackupFolderRefused
        | ErrorCode::BackgroundFailed
        | ErrorCode::ReadOnly => -32000,
    }
}
