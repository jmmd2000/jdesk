//! Text of a tool call, fetched separately from the chat.

use std::sync::Arc;

use axum::Json;
use axum::extract::{Path, Query, State};
use axum::http::{HeaderMap, StatusCode, header};
use axum::response::{IntoResponse, Response};
use jdesk_core::record::ToolCall;
use jdesk_core::secrets::hide_secrets;
use jdesk_core::translate::{read_command, strip_terminal_codes};
use jdesk_store::{ContentStore, StoreError};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use tokio::sync::Semaphore;

use super::content::{not_signed_in, sessions};
use super::{Api, ServerError};
use crate::error::HelperError;

const PREVIEW_BYTES: usize = 32 * 1024;
/// Each read can hold a whole output in memory, so only a few run at once.
static READS: Semaphore = Semaphore::const_new(2);

#[derive(Deserialize)]
pub struct QueryText {
    #[serde(default)]
    all: bool,
}

#[derive(Serialize)]
struct CallText {
    input: Option<String>,
    output: Option<String>,
    has_more: bool,
}

pub async fn serve(
    State(api): State<Arc<Api>>,
    Path(id): Path<String>,
    Query(query): Query<QueryText>,
    headers: HeaderMap,
) -> Result<Response, ServerError> {
    if sessions(&api, &headers).is_empty() {
        return Ok(not_signed_in());
    }
    let call = api
        .readers
        .read(move |reader| reader.tool_call(&id))
        .await
        .map_err(|error| ServerError::log(&api, &error))?;
    let Some(call) = call else {
        return Ok(StatusCode::NOT_FOUND.into_response());
    };
    // Nothing closes it, and without a place the read would only run beside more of the others.
    let place = READS.acquire().await.ok();
    let contents = Arc::clone(&api.contents);
    let read = tokio::task::spawn_blocking(move || {
        let _place = place;
        call_text(&contents, call, query.all)
    })
    .await
    .map_err(|error| ServerError::log(&api, &HelperError::Task(error)))?;
    let text = read.map_err(|error| ServerError::log(&api, &error.into()))?;
    Ok((
        [
            (header::CACHE_CONTROL, "no-store"),
            (header::X_CONTENT_TYPE_OPTIONS, "nosniff"),
        ],
        Json(text),
    )
        .into_response())
}

fn call_text(contents: &ContentStore, call: ToolCall, all: bool) -> Result<CallText, StoreError> {
    let is_command = call.kind == "execute";
    let input = read(contents, call.input_hash, call.input_preview)?.map(|input| {
        let input = if is_command {
            serde_json::from_str::<Value>(&input)
                .ok()
                .and_then(|value| read_command(&value))
                .unwrap_or(input)
        } else {
            input
        };
        plain(&input)
    });
    let live = if call.ended_at.is_none() {
        contents.read_live_tool_output(&call.id)?
    } else {
        None
    };
    let output = if let Some(bytes) = live {
        Some(text_of(bytes))
    } else {
        read(contents, call.output_hash, call.output_preview)?
    };
    let mut output = output.map(|output| plain(&output));
    let mut has_more = false;
    if let Some(output) = output.as_mut()
        && !all
        && output.len() > PREVIEW_BYTES
    {
        has_more = true;
        if is_command {
            let from = output.ceil_char_boundary(output.len() - PREVIEW_BYTES);
            output.drain(..from);
        } else {
            output.truncate(output.floor_char_boundary(PREVIEW_BYTES));
        }
    }
    Ok(CallText {
        input,
        output,
        has_more,
    })
}

fn read(
    contents: &ContentStore,
    hash: Option<String>,
    preview: Option<String>,
) -> Result<Option<String>, StoreError> {
    match hash {
        Some(hash) => {
            let bytes = contents.read(&hash)?;
            Ok(Some(text_of(bytes)))
        }
        None => Ok(preview),
    }
}

fn text_of(bytes: Vec<u8>) -> String {
    String::from_utf8(bytes)
        .unwrap_or_else(|error| String::from_utf8_lossy(error.as_bytes()).into_owned())
}

fn plain(text: &str) -> String {
    hide_secrets(&strip_terminal_codes(text))
}
