//! The built interface, and the content policy that goes with it.

use std::io::ErrorKind;
use std::path::Path;
use std::sync::Arc;

use axum::body::Body;
use axum::extract::{Request, State};
use axum::http::{HeaderValue, StatusCode, header};
use axum::response::{Html, IntoResponse, Response};
use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use sha2::{Digest, Sha256};
use tower_http::services::ServeDir;

use super::{Api, ServerError};
use crate::error::HelperError;

/// The page that starts the interface. The interface is a single-page app, so every unknown path gets it, except one of
/// `BUILT_FILES`.
pub const PAGE: &str = "index.html";
/// What the build made for the page to load. A file of another build is not there.
const BUILT_FILES: &str = "/_app/";
/// Files with a hash in their name, which never change.
const HASHED_FILES: &str = "/_app/immutable/";
/// The policy of everything but the page. More than one path can lead to the page's file,
/// so a file that is sent as it is may be the page.
const CLOSED_POLICY: HeaderValue =
    HeaderValue::from_static("default-src 'none'; frame-ancestors 'none'");

/// Sends the page or a file. Every answer has a content policy.
pub async fn serve(State(api): State<Arc<Api>>, request: Request) -> Response {
    let mut response = page_or_file(&api, request).await.into_response();
    response
        .headers_mut()
        .entry(header::CONTENT_SECURITY_POLICY)
        .or_insert(CLOSED_POLICY);
    response
}

async fn page_or_file(api: &Api, request: Request) -> Result<Response, ServerError> {
    let Some(folder) = &api.interface else {
        let text = "JDESK_INTERFACE is not set, so there is no interface to show.";
        return Ok((StatusCode::NOT_FOUND, text).into_response());
    };
    let path = request.uri().path().to_string();
    if path == format!("/{PAGE}") {
        return Ok(page(folder, api.pages.origin()).await);
    }

    let mut files = ServeDir::new(folder).append_index_html_on_directories(false);
    let found = match files.try_call(request).await {
        Ok(found) if found.status() == StatusCode::NOT_FOUND => {
            return Ok(missing(&path, folder, api.pages.origin()).await);
        }
        Ok(found) => found,
        Err(error) if matches!(error.kind(), ErrorKind::NotFound | ErrorKind::NotADirectory) => {
            return Ok(missing(&path, folder, api.pages.origin()).await);
        }
        Err(error) => {
            let error = HelperError::io("read a file in", folder)(error);
            return Err(ServerError::log(api, &error));
        }
    };

    let mut response = found.map(Body::new);
    let keep = if path.starts_with(HASHED_FILES) {
        "public, max-age=31536000, immutable"
    } else {
        "no-cache"
    };
    let headers = response.headers_mut();
    headers.insert(header::CACHE_CONTROL, HeaderValue::from_static(keep));
    headers.insert(
        header::X_CONTENT_TYPE_OPTIONS,
        HeaderValue::from_static("nosniff"),
    );
    Ok(response)
}

/// The answer for a path with no file.
async fn missing(path: &str, folder: &Path, artefact_origin: &str) -> Response {
    if path.starts_with(BUILT_FILES) {
        let not_kept = [(header::CACHE_CONTROL, "no-store")];
        return (StatusCode::NOT_FOUND, not_kept, "There is no such file.").into_response();
    }
    page(folder, artefact_origin).await
}

/// The page is read each time, so a new build shows without a restart of the helper.
async fn page(folder: &Path, artefact_origin: &str) -> Response {
    let Ok(page) = tokio::fs::read_to_string(folder.join(PAGE)).await else {
        let text = "The interface is not built. Run `pnpm build`.";
        return (StatusCode::NOT_FOUND, text).into_response();
    };
    let headers = [
        (
            header::CONTENT_SECURITY_POLICY,
            content_policy(&page, artefact_origin),
        ),
        (header::CACHE_CONTROL, "no-cache".to_string()),
        (header::X_CONTENT_TYPE_OPTIONS, "nosniff".to_string()),
    ];
    (headers, Html(page)).into_response()
}

/// Everything comes from the helper itself, and a frame only from its port for artefacts. The page's own start script is inline, so it is allowed by its hash.
/// Styles may be inline, because Svelte's transitions and `style` attributes need it.
fn content_policy(page: &str, artefact_origin: &str) -> String {
    let mut scripts = "'self'".to_string();
    for script in inline_scripts(page) {
        let hash = STANDARD.encode(Sha256::digest(script));
        scripts.push_str(&format!(" 'sha256-{hash}'"));
    }
    [
        "default-src 'self'",
        &format!("script-src {scripts}"),
        "connect-src 'self'",
        "img-src 'self'",
        "manifest-src 'self'",
        &format!("frame-src {artefact_origin}"),
        "style-src 'self' 'unsafe-inline'",
        "object-src 'none'",
        "base-uri 'none'",
        "form-action 'none'",
        "frame-ancestors 'none'",
    ]
    .join("; ")
}

/// The text of each script that is written in the page. A script with a `src` has none.
fn inline_scripts(page: &str) -> Vec<&str> {
    let mut scripts = Vec::new();
    for part in page.split("<script").skip(1) {
        let Some((attributes, rest)) = part.split_once('>') else {
            continue;
        };
        let Some((script, _)) = rest.split_once("</script>") else {
            continue;
        };
        if !attributes.contains("src=") {
            scripts.push(script);
        }
    }
    scripts
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn allows_an_inline_script_by_its_hash_and_no_other() {
        let page = "<head><script src=\"/one.js\"></script></head><script>alert(1)</script>";
        let policy = content_policy(page, "http://127.0.0.1:4830");
        // From: printf %s 'alert(1)' | openssl dgst -sha256 -binary | base64
        let expected = "script-src 'self' 'sha256-bhHHL3z2vDgxUt0W3dWQOrprscmda2Y5pLsLg4GF+pI=';";
        assert!(policy.contains(expected), "{policy}");
    }
}
