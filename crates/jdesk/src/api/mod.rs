//! The HTTP server: the interface's files, the sign-in, the health route and the WebSocket.

mod artefacts;
mod background;
mod chats;
mod client;
mod connections;
mod content;
mod headers;
mod health;
mod interface;
mod mcp;
mod report;
mod servers;
mod settings;
mod sign_in;
mod tool_text;

use std::net::Ipv4Addr;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use axum::extract::ws::WebSocketUpgrade;
use axum::extract::ws::rejection::WebSocketUpgradeRejection;
use axum::extract::{Query, Request, State};
use axum::http::{HeaderMap, HeaderName, StatusCode, header};
use axum::middleware::{self, Next};
use axum::response::{IntoResponse, Response};
use axum::routing::{any, get, post};
use axum::{Extension, Router};
use jdesk_store::{ContentStore, DataFolder};
use serde::Deserialize;
use tokio::net::TcpListener;

use self::connections::{Limits, Place};
use crate::artefact_server::ArtefactPages;
use crate::chats::{Chats, InstalledAdapter};
use crate::clock;
use crate::error::HelperError;
use crate::log::Log;
use crate::readers::Readers;
use crate::servers::Servers;
use crate::windows::Windows;
use crate::writer::Writer;

pub use self::connections::pause_after_failed_accept;
pub use self::interface::PAGE;
pub use self::settings::SettingsPlace;
pub use self::sign_in::SignIn;

/// The largest message a client may send.
const LARGEST_MESSAGE_BYTES: usize = 1024 * 1024;
/// A browser tab keeps one WebSocket and up to six other connections.
const LIMITS: Limits = Limits {
    connections: 128,
    headers: Duration::from_secs(10),
};

/// What every request needs.
pub struct Api {
    pub port: u16,
    /// New each time the helper starts.
    pub run_id: String,
    pub folder: DataFolder,
    pub adapters: Vec<InstalledAdapter>,
    pub readers: Arc<Readers>,
    pub writer: Writer,
    pub contents: Arc<ContentStore>,
    /// The chats in this folder are left out of the chat list.
    pub hidden_folder: Option<String>,
    pub chats: Arc<Chats>,
    pub servers: Arc<Servers>,
    pub settings: SettingsPlace,
    pub windows: Arc<Windows>,
    pub sign_in: SignIn,
    /// The pages that the second port shows.
    pub pages: Arc<ArtefactPages>,
    /// The folder of the built interface.
    pub interface: Option<PathBuf>,
    pub log: Arc<Log>,
}

/// The one address the helper answers on.
pub fn address(port: u16) -> String {
    format!("http://{}:{port}", Ipv4Addr::LOCALHOST)
}

/// The address of jdesk's own MCP server.
pub fn own_server_address(port: u16) -> String {
    format!("{}{}", address(port), mcp::PATH)
}

/// Opens the port on this computer only. Port 0 takes any free one.
pub async fn listen(port: u16) -> Result<TcpListener, HelperError> {
    TcpListener::bind((Ipv4Addr::LOCALHOST, port))
        .await
        .map_err(|source| HelperError::Listen { port, source })
}

/// Answers requests until the task is stopped.
pub async fn serve(listener: TcpListener, api: Arc<Api>) {
    let log = api.log.clone();
    let router = Router::new()
        .route("/health", get(health::health))
        .route("/start", get(start))
        .route("/api", any(connect))
        .route("/content", post(content::upload))
        .route("/content/{hash}", get(content::serve))
        .route("/tool-calls/{id}", get(tool_text::serve))
        .fallback(interface::serve)
        .layer(middleware::from_fn_with_state(api.clone(), check_headers))
        // Agents call it, and a program sends no `Origin`. It checks the other headers itself.
        .route(mcp::PATH, post(mcp::answer))
        .with_state(api);
    serve_router(listener, router, log).await;
}

/// Answers requests on one port, with the limits that every port has.
pub async fn serve_router(listener: TcpListener, router: Router, log: Arc<Log>) {
    connections::serve(listener, router, LIMITS, log).await;
}

async fn check_headers(State(api): State<Arc<Api>>, request: Request, next: Next) -> Response {
    match headers::check(request.method(), request.headers(), api.port) {
        Ok(()) => next.run(request).await,
        Err(refused) => (StatusCode::FORBIDDEN, refused.to_string()).into_response(),
    }
}

#[derive(Deserialize)]
struct StartQuery {
    token: String,
    /// The page that opens. The first one when it is not given.
    to: Option<String>,
}

/// Whether this is the address of the Desk or of a chat. Any other could take the page secret in the fragment elsewhere.
fn is_place(path: &str) -> bool {
    const LONGEST_ID: usize = 64;
    let is_id = |id: &str| {
        (1..=LONGEST_ID).contains(&id.len())
            && id
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-')
    };
    path == "/desk" || path.strip_prefix("/chat/").is_some_and(is_id)
}

/// Swaps a one-time token for a sign-in, then opens the interface. The page secret goes in the fragment,
/// which a browser never sends to a server.
async fn start(
    State(api): State<Arc<Api>>,
    Query(query): Query<StartQuery>,
    headers: HeaderMap,
) -> Result<Response, ServerError> {
    let not_kept: [(HeaderName, &str); 2] = [
        (header::CACHE_CONTROL, "no-store"),
        (header::REFERRER_POLICY, "no-referrer"),
    ];
    let replaced = sign_in::cookie_values(&headers, api.port);
    let session = api
        .sign_in
        .use_start_token(&query.token, &replaced, clock::now_milliseconds())
        .map_err(|error| ServerError::log(&api, &error))?;
    let Some(session) = session else {
        let text =
            "This start address has been used or is too old. Run `jdesk open` for a new one.";
        return Ok((StatusCode::FORBIDDEN, not_kept, text).into_response());
    };
    let place = query.to.filter(|to| is_place(to));
    let place = place.as_deref().unwrap_or("/");
    let to_interface = [
        (
            header::LOCATION,
            format!("{place}#page_secret={}", session.page_secret),
        ),
        (
            header::SET_COOKIE,
            sign_in::cookie_to_set(api.port, &session.cookie),
        ),
    ];
    Ok((StatusCode::SEE_OTHER, not_kept, to_interface).into_response())
}

/// Opens the WebSocket. The cookie opens it, and `hello` then needs the page secret.
/// A client with a good cookie that asks for the page without one gets 400 or 426,
/// so a page can tell a missing sign-in (401) from a helper that is not there.
async fn connect(
    State(api): State<Arc<Api>>,
    Extension(place): Extension<Place>,
    headers: HeaderMap,
    upgrade: Result<WebSocketUpgrade, WebSocketUpgradeRejection>,
) -> Response {
    let cookies = sign_in::cookie_values(&headers, api.port);
    let sessions = api.sign_in.sessions_of(&cookies, clock::now_milliseconds());
    if sessions.is_empty() {
        let text = "Not signed in. Run `jdesk open` for a start address.";
        return (StatusCode::UNAUTHORIZED, text).into_response();
    }
    match upgrade {
        Ok(upgrade) => {
            upgrade
                .max_message_size(LARGEST_MESSAGE_BYTES)
                .on_upgrade(move |socket| async move {
                    client::talk(socket, api, sessions).await;
                    drop(place);
                })
        }
        Err(rejection) => rejection.into_response(),
    }
}

/// A failure of the helper itself. The client gets no detail, and the log has the reason.
struct ServerError;

impl ServerError {
    fn log(api: &Api, error: &HelperError) -> ServerError {
        api.log.failure("a request failed", &error);
        ServerError
    }
}

impl IntoResponse for ServerError {
    fn into_response(self) -> Response {
        let text = "The helper failed. Its log has the reason.";
        (StatusCode::INTERNAL_SERVER_ERROR, text).into_response()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_sign_in_leads_only_to_the_desk_or_a_chat() {
        for path in ["/desk", "/chat/0f3a-11"] {
            assert!(is_place(path), "{path}");
        }
        for path in [
            "",
            "/",
            "desk",
            "//example.com",
            "/chat/",
            "/chat/..",
            "/chat//example.com",
            "/chat/a/b",
            "/chat/a#b",
            "/chat/a\r\nSet-Cookie: b",
            "https://example.com/chat/a",
        ] {
            assert!(!is_place(path), "{path}");
        }
    }
}
