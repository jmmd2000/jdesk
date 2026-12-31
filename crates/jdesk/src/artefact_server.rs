//! The second port. It shows a page that an agent made, and nothing else, each at an address that works once.
//!
//! A page here is on another origin than the interface, and its headers shut it off from everything:
//! - `sandbox` gives it an origin of its own, with no storage and no cookies, also in a tab of its own.
//! - `default-src 'none'` leaves it nothing to load. What it needs has to be in the page.
//! - `Connection-Allowlist: ()` closes what the content policy does not cover, such as WebRTC, name lookups and links.
//!   Chrome has it from version 152, and other browsers pass over it.

use std::collections::HashMap;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use axum::Router;
use axum::extract::{Request, State};
use axum::http::{HeaderName, HeaderValue, Method, StatusCode, header};
use axum::response::{IntoResponse, Response};
use jdesk_store::ContentStore;
use tokio::net::TcpListener;

use crate::api;
use crate::error::HelperError;
use crate::log::Log;
use crate::random;

/// How long an address that nobody opens works.
const OFFER_LASTS: Duration = Duration::from_secs(60);
const NO_FEATURES: &str = "camera=(), microphone=(), geolocation=(), display-capture=(), clipboard-read=(), clipboard-write=()";

/// The pages that may be opened now, each once.
pub struct ArtefactPages {
    /// The origin of the second port.
    origin: String,
    /// The origin of the interface, the only one that may put a page in a frame.
    framed_by: String,
    offers: Mutex<HashMap<String, Offer>>,
}

struct Offer {
    content_hash: String,
    has_scripts: bool,
    offered_at: Instant,
}

impl ArtefactPages {
    pub fn new(port: u16, interface_port: u16) -> ArtefactPages {
        ArtefactPages {
            origin: api::address(port),
            framed_by: api::address(interface_port),
            offers: Mutex::new(HashMap::new()),
        }
    }

    pub fn origin(&self) -> &str {
        &self.origin
    }

    /// Makes an address that shows this content once, within a minute.
    pub fn offer(&self, content_hash: String, has_scripts: bool) -> Result<String, HelperError> {
        let token = random::token()?;
        let mut offers = self.offers();
        offers.retain(|_, offer| offer.offered_at.elapsed() <= OFFER_LASTS);
        let offer = Offer {
            content_hash,
            has_scripts,
            offered_at: Instant::now(),
        };
        offers.insert(token.clone(), offer);
        Ok(format!("{}/{token}", self.origin))
    }

    fn take(&self, token: &str) -> Option<Offer> {
        let offer = self.offers().remove(token)?;
        (offer.offered_at.elapsed() <= OFFER_LASTS).then_some(offer)
    }

    fn offers(&self) -> MutexGuard<'_, HashMap<String, Offer>> {
        self.offers.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn content_policy(&self, has_scripts: bool) -> String {
        let (sandbox, scripts) = match has_scripts {
            true => ("sandbox allow-scripts", "script-src 'unsafe-inline'; "),
            false => ("sandbox", ""),
        };
        format!(
            "{sandbox}; default-src 'none'; {scripts}style-src 'unsafe-inline'; img-src data:; font-src data:; \
             media-src data:; base-uri 'none'; form-action 'none'; frame-ancestors {}",
            self.framed_by
        )
    }
}

struct Server {
    pages: Arc<ArtefactPages>,
    contents: Arc<ContentStore>,
    log: Arc<Log>,
}

/// Answers requests until the task is stopped.
pub async fn serve(
    listener: TcpListener,
    pages: Arc<ArtefactPages>,
    contents: Arc<ContentStore>,
    log: Arc<Log>,
) {
    let server = Arc::new(Server {
        pages,
        contents,
        log: log.clone(),
    });
    let router = Router::new().fallback(show).with_state(server);
    api::serve_router(listener, router, log).await;
}

/// Everything but the first `GET` of an address gets the same 404. A request for another host does not use it up.
async fn show(State(server): State<Arc<Server>>, request: Request) -> Response {
    let not_found = || StatusCode::NOT_FOUND.into_response();
    let host = request.headers().get(header::HOST);
    let is_own_host = host.is_some_and(|host| {
        let own = server.pages.origin().trim_start_matches("http://");
        host == own
    });
    if request.method() != Method::GET || !is_own_host {
        return not_found();
    }
    let Some(offer) = server
        .pages
        .take(request.uri().path().trim_start_matches('/'))
    else {
        return not_found();
    };

    let contents = Arc::clone(&server.contents);
    let hash = offer.content_hash;
    let read = tokio::task::spawn_blocking(move || contents.read(&hash)).await;
    let bytes = match read {
        Ok(Ok(bytes)) => bytes,
        Ok(Err(error)) => {
            server
                .log
                .error(&format!("could not show an artefact: {error}"));
            return not_found();
        }
        Err(error) => {
            server
                .log
                .error(&format!("could not show an artefact: {error}"));
            return not_found();
        }
    };
    let Ok(policy) = HeaderValue::from_str(&server.pages.content_policy(offer.has_scripts)) else {
        return not_found();
    };
    let headers = [
        (header::CONTENT_TYPE, "text/html; charset=utf-8"),
        (HeaderName::from_static("connection-allowlist"), "()"),
        (header::X_CONTENT_TYPE_OPTIONS, "nosniff"),
        (header::REFERRER_POLICY, "no-referrer"),
        (header::CACHE_CONTROL, "no-store"),
        (
            HeaderName::from_static("cross-origin-resource-policy"),
            "same-origin",
        ),
        (header::X_DNS_PREFETCH_CONTROL, "off"),
        (HeaderName::from_static("permissions-policy"), NO_FEATURES),
    ]
    .map(|(name, value)| (name, HeaderValue::from_static(value)));
    ([(header::CONTENT_SECURITY_POLICY, policy)], headers, bytes).into_response()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_address_that_is_too_old_shows_nothing() {
        let pages = ArtefactPages::new(4830, 4820);
        let address = pages.offer("hash".to_string(), false).unwrap();
        let token = address.strip_prefix("http://127.0.0.1:4830/").unwrap();
        let too_old = Instant::now().checked_sub(OFFER_LASTS + Duration::from_secs(1));
        pages.offers().get_mut(token).unwrap().offered_at = too_old.unwrap();
        assert!(pages.take(token).is_none());
    }
}
