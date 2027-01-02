//! Content files: `POST /content` keeps a file for a prompt or a server, and `GET /content/<hash>` gives any file to a signed-in
//! browser.

use std::sync::Arc;

use axum::Json;
use axum::body::Body;
use axum::extract::{Path, State};
use axum::http::{HeaderMap, HeaderName, HeaderValue, StatusCode, header};
use axum::response::{IntoResponse, Response};
use jdesk_core::api::ContentReply;
use jdesk_core::attachment::{BadFile, LARGEST_IMAGE, check_file, image_type};
use jdesk_store::StoreError;

use super::sign_in::{self, Session};
use super::{Api, ServerError};
use crate::clock;
use crate::error::HelperError;

/// The header with the page secret. A cookie goes to every port of this computer, so it is not enough for a write.
const PAGE_SECRET: HeaderName = HeaderName::from_static("x-page-secret");
/// Nothing that a content file holds may run or load anything, whatever a browser takes it for.
const CLOSED_POLICY: &str = "default-src 'none'; frame-ancestors 'none'; sandbox";

/// Keeps the bytes and gives their hash.
pub async fn upload(
    State(api): State<Arc<Api>>,
    headers: HeaderMap,
    body: Body,
) -> Result<Response, ServerError> {
    let page_secret = headers
        .get(PAGE_SECRET)
        .and_then(|value| value.to_str().ok())
        .unwrap_or_default();
    let is_signed_in = sessions(&api, &headers)
        .iter()
        .any(|session| session.has_page_secret(page_secret));
    if !is_signed_in {
        return Ok(not_signed_in());
    }

    // Fails for a body over the limit, and for a client that went away.
    let Ok(bytes) = axum::body::to_bytes(body, LARGEST_IMAGE).await else {
        return Ok(refused(BadFile::TooLarge));
    };
    if let Err(reason) = check_file(&bytes) {
        return Ok(refused(reason));
    }
    let hash = api
        .writer
        .save_upload(bytes.to_vec())
        .await
        .map_err(|error| ServerError::log(&api, &error))?;
    Ok(Json(ContentReply { hash }).into_response())
}

fn refused(reason: BadFile) -> Response {
    let status = match reason {
        BadFile::Empty => StatusCode::BAD_REQUEST,
        BadFile::TooLarge | BadFile::TextTooLarge => StatusCode::PAYLOAD_TOO_LARGE,
        BadFile::WrongKind => StatusCode::UNSUPPORTED_MEDIA_TYPE,
    };
    (status, format!("The file {reason}.")).into_response()
}

/// Sends one file. Only an image gets its own type, because anything else could be a page that runs a script.
/// The page secret is not asked for, because an `<img>` can't send one.
pub async fn serve(
    State(api): State<Arc<Api>>,
    Path(hash): Path<String>,
    headers: HeaderMap,
) -> Result<Response, ServerError> {
    if sessions(&api, &headers).is_empty() {
        return Ok(not_signed_in());
    }
    let contents = Arc::clone(&api.contents);
    let read = tokio::task::spawn_blocking(move || contents.read(&hash))
        .await
        .map_err(|error| ServerError::log(&api, &HelperError::Task(error)))?;
    let bytes = match read {
        Ok(bytes) => bytes,
        Err(StoreError::ContentMissing(_)) => {
            return Ok((StatusCode::NOT_FOUND, "There is no such file.").into_response());
        }
        Err(error) => return Err(ServerError::log(&api, &error.into())),
    };
    let content_type = image_type(&bytes).unwrap_or("application/octet-stream");
    let headers = [
        (header::CONTENT_TYPE, content_type),
        (header::X_CONTENT_TYPE_OPTIONS, "nosniff"),
        (header::CONTENT_SECURITY_POLICY, CLOSED_POLICY),
        // The hash names these bytes and no others.
        (
            header::CACHE_CONTROL,
            "private, max-age=31536000, immutable",
        ),
    ]
    .map(|(name, value)| (name, HeaderValue::from_static(value)));
    Ok((headers, bytes).into_response())
}

pub(super) fn sessions(api: &Api, headers: &HeaderMap) -> Vec<Session> {
    let cookies = sign_in::cookie_values(headers, api.port);
    api.sign_in.sessions_of(&cookies, clock::now_milliseconds())
}

pub(super) fn not_signed_in() -> Response {
    let text = "Not signed in. Run `jdesk open` for a start address.";
    (StatusCode::UNAUTHORIZED, text).into_response()
}
