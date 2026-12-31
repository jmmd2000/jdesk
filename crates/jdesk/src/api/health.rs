//! `GET /health`: whether the helper and its database answer, and which build this is.

use std::sync::Arc;

use axum::Json;
use axum::extract::State;
use axum::http::{StatusCode, header};
use axum::response::{IntoResponse, Response};
use serde_json::json;

use super::Api;

pub async fn health(State(api): State<Arc<Api>>) -> Response {
    let answer = api.readers.read(|reader| reader.ping()).await;
    let (code, status) = match answer {
        Ok(()) => (StatusCode::OK, "ok"),
        Err(error) => {
            api.log.error(&format!(
                "the health check could not read the database: {error}"
            ));
            (StatusCode::SERVICE_UNAVAILABLE, "unhealthy")
        }
    };
    let body = json!({
        "status": status,
        "version": env!("CARGO_PKG_VERSION"),
        "gitSHA": env!("JDESK_GIT_SHA"),
        "builtAt": env!("JDESK_BUILT_AT"),
    });
    (code, [(header::CACHE_CONTROL, "no-store")], Json(body)).into_response()
}
