//! jdesk's own MCP server, which lets the agent of a chat start subagents in other agents. It is one route that takes
//! JSON-RPC messages, as the streamable HTTP transport of MCP has it. It keeps no session.

use std::convert::Infallible;
use std::sync::Arc;

use axum::Json;
use axum::extract::State;
use axum::http::{HeaderMap, StatusCode, header};
use axum::response::sse::{self, KeepAlive, Sse};
use axum::response::{IntoResponse, Response};
use futures_util::stream;
use jdesk_core::subagent_tools::{
    SERVER_NAME, START_TOOL, StartArguments, WAIT_TOOL, WaitArguments, describe, tools,
};
use serde::de::DeserializeOwned;
use serde_json::{Value, json};

use super::{Api, headers};
use crate::chats::ChildError;

pub const PATH: &str = "/mcp";

/// The versions of MCP that this server speaks, the newest last. An agent that asks for another one gets the newest.
const VERSIONS: [&str; 3] = ["2025-03-26", "2025-06-18", "2025-11-25"];
const METHOD_NOT_FOUND: i64 = -32601;
const INVALID_PARAMS: i64 = -32602;

/// Why a call to a tool gave no answer.
#[derive(Debug, thiserror::Error)]
enum CallError {
    #[error("There is no tool {0:?}.")]
    UnknownTool(String),
    #[error("The arguments do not fit the tool: {0}.")]
    BadArguments(serde_json::Error),
    #[error(transparent)]
    Child(#[from] ChildError),
}

/// Only a request with the token of a chat whose agent runs gets an answer.
pub async fn answer(State(api): State<Arc<Api>>, headers: HeaderMap, body: String) -> Response {
    if let Err(refused) = headers::check_source(&headers, api.port) {
        return (StatusCode::FORBIDDEN, refused.to_string()).into_response();
    }
    let Some(chat_id) = token(&headers).and_then(|token| api.chats.caller(token)) else {
        return StatusCode::UNAUTHORIZED.into_response();
    };
    let Ok(message) = serde_json::from_str::<Value>(&body) else {
        return StatusCode::BAD_REQUEST.into_response();
    };
    let Some(id) = message.get("id").cloned() else {
        // A notification. A call that is cancelled ends when the agent closes its connection.
        return StatusCode::ACCEPTED.into_response();
    };
    let params = message["params"].clone();
    match message["method"].as_str().unwrap_or_default() {
        "initialize" => reply(&id, &initialize(&params)),
        "ping" => reply(&id, &json!({})),
        "tools/list" => match api.chats.agents_for_children(&chat_id).await {
            Ok(offered) => reply(&id, &json!({ "tools": tools(&offered) })),
            Err(error) => {
                note_fault(&api, &error);
                refuse(&id, INVALID_PARAMS, &error.to_string())
            }
        },
        "tools/call" => stream_call(api, chat_id, id, params),
        other => refuse(
            &id,
            METHOD_NOT_FOUND,
            &format!("There is no method {other:?}."),
        ),
    }
}

fn token(headers: &HeaderMap) -> Option<&str> {
    let value = headers.get(header::AUTHORIZATION)?.to_str().ok()?;
    value.strip_prefix("Bearer ")
}

fn initialize(params: &Value) -> Value {
    let wanted = VERSIONS
        .iter()
        .find(|version| params["protocolVersion"] == **version);
    json!({
        "protocolVersion": wanted.unwrap_or(&VERSIONS[VERSIONS.len() - 1]),
        "capabilities": { "tools": {} },
        "serverInfo": { "name": SERVER_NAME, "version": env!("CARGO_PKG_VERSION") },
    })
}

/// Answers with a stream that opens at once, because Claude gives up on a call that has no headers after a minute.
/// When the agent closes the connection, the call is dropped.
fn stream_call(api: Arc<Api>, chat_id: String, id: Value, params: Value) -> Response {
    let answer = async move {
        let called = call(&api, &chat_id, &params).await;
        if let Err(CallError::Child(error)) = &called {
            note_fault(&api, error);
        }
        let is_error = called.is_err();
        let text = called.unwrap_or_else(|error| error.to_string());
        let content = json!([{ "type": "text", "text": text }]);
        let result = json!({ "content": content, "isError": is_error });
        let message = json!({ "jsonrpc": "2.0", "id": id, "result": result });
        let event = sse::Event::default().event("message");
        Ok::<sse::Event, Infallible>(event.data(message.to_string()))
    };
    Sse::new(stream::once(answer))
        .keep_alive(KeepAlive::default())
        .into_response()
}

async fn call(api: &Api, chat_id: &str, params: &Value) -> Result<String, CallError> {
    match params["name"].as_str().unwrap_or_default() {
        START_TOOL => {
            let wanted: StartArguments = arguments(params)?;
            let child_id = api.chats.start_child(chat_id, wanted).await?;
            Ok(format!(
                "Started. Its ID is {child_id}. Get its answer with {WAIT_TOOL}."
            ))
        }
        WAIT_TOOL => {
            let WaitArguments { ids } = arguments(params)?;
            let children = api.chats.wait_a_while_for_children(chat_id, &ids).await?;
            Ok(describe(&children))
        }
        other => Err(CallError::UnknownTool(other.to_string())),
    }
}

fn arguments<Arguments: DeserializeOwned>(params: &Value) -> Result<Arguments, CallError> {
    serde_json::from_value(params["arguments"].clone()).map_err(CallError::BadArguments)
}

/// The agent reads why something was refused. A fault of the helper also goes in the log.
fn note_fault(api: &Api, error: &ChildError) {
    if let ChildError::Chat(error) = error {
        api.log
            .error(&format!("a call for a subagent failed: {error}"));
    }
}

fn reply(id: &Value, result: &Value) -> Response {
    Json(json!({ "jsonrpc": "2.0", "id": id, "result": result })).into_response()
}

fn refuse(id: &Value, code: i64, message: &str) -> Response {
    let error = json!({ "code": code, "message": message });
    Json(json!({ "jsonrpc": "2.0", "id": id, "error": error })).into_response()
}
