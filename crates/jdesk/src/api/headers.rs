//! The checks that turn away a page from another web server, before anything else looks at a request.

use axum::http::header::{HOST, HeaderName, ORIGIN, UPGRADE};
use axum::http::{HeaderMap, Method};

use super::address;

const FETCH_SITE: HeaderName = HeaderName::from_static("sec-fetch-site");

#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum Refused {
    #[error("jdesk answers only on its own address, which starts with 127.0.0.1")]
    Host,
    #[error("this request came from another site")]
    Origin,
    #[error("this request does not say which site it came from")]
    NoOrigin,
}

/// `Host` must be the helper's own address. An `Origin` must be too, and the WebSocket and every write need one.
/// The fetch-site header is how a browser says where a read came from. A program that is not a browser sends none.
pub fn check(method: &Method, headers: &HeaderMap, port: u16) -> Result<(), Refused> {
    check_source(headers, port)?;
    let reads = matches!(*method, Method::GET | Method::HEAD | Method::OPTIONS);
    let needs_origin = !reads || headers.contains_key(UPGRADE);
    if needs_origin && !headers.contains_key(ORIGIN) {
        return Err(Refused::NoOrigin);
    }
    Ok(())
}

/// The same checks for a route that programs call with a token of their own. They send no `Origin`, so a write needs none.
pub fn check_source(headers: &HeaderMap, port: u16) -> Result<(), Refused> {
    let own_origin = address(port);
    let own_host = own_origin.trim_start_matches("http://");
    if !headers.get(HOST).is_some_and(|host| host == own_host) {
        return Err(Refused::Host);
    }
    if headers
        .get(ORIGIN)
        .is_some_and(|origin| origin != own_origin.as_str())
    {
        return Err(Refused::Origin);
    }
    match headers.get(FETCH_SITE) {
        // `none` is an address the user typed or opened from outside a browser.
        Some(site) if site != "same-origin" && site != "none" => Err(Refused::Origin),
        _ => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const OWN_HOST: (&str, &str) = ("host", "127.0.0.1:4820");
    const OWN_ORIGIN: (&str, &str) = ("origin", "http://127.0.0.1:4820");
    const WEBSOCKET: (&str, &str) = ("upgrade", "websocket");

    fn check_with(method: Method, pairs: &[(&'static str, &str)]) -> Result<(), Refused> {
        let mut headers = HeaderMap::new();
        for (name, value) in pairs {
            headers.insert(*name, value.parse().unwrap());
        }
        check(&method, &headers, 4820)
    }

    #[test]
    fn only_its_own_host_is_accepted() {
        assert_eq!(check_with(Method::GET, &[OWN_HOST]), Ok(()));
        for host in [
            "localhost:4820",
            "127.0.0.1",
            "127.0.0.1:4821",
            "127.0.0.1:48200",
            "[::1]:4820",
            "example.com",
        ] {
            assert_eq!(
                check_with(Method::GET, &[("host", host)]),
                Err(Refused::Host),
                "{host}"
            );
        }
        assert_eq!(check_with(Method::GET, &[]), Err(Refused::Host));
    }

    #[test]
    fn another_origin_is_refused_for_reads_writes_and_the_websocket() {
        for origin in [
            "http://127.0.0.1:3000",
            "http://localhost:4820",
            "https://127.0.0.1:4820",
            "null",
        ] {
            let origin = ("origin", origin);
            assert_eq!(
                check_with(Method::GET, &[OWN_HOST, origin]),
                Err(Refused::Origin)
            );
            assert_eq!(
                check_with(Method::POST, &[OWN_HOST, origin]),
                Err(Refused::Origin)
            );
            assert_eq!(
                check_with(Method::GET, &[OWN_HOST, origin, WEBSOCKET]),
                Err(Refused::Origin)
            );
        }
    }

    #[test]
    fn a_write_and_the_websocket_need_an_origin() {
        assert_eq!(
            check_with(Method::POST, &[OWN_HOST]),
            Err(Refused::NoOrigin)
        );
        assert_eq!(
            check_with(Method::GET, &[OWN_HOST, WEBSOCKET]),
            Err(Refused::NoOrigin)
        );
        assert_eq!(check_with(Method::POST, &[OWN_HOST, OWN_ORIGIN]), Ok(()));
        assert_eq!(
            check_with(Method::GET, &[OWN_HOST, OWN_ORIGIN, WEBSOCKET]),
            Ok(())
        );
    }

    #[test]
    fn a_read_from_another_site_is_refused() {
        for (site, expected) in [
            ("same-origin", Ok(())),
            ("none", Ok(())),
            // Another port of this computer.
            ("same-site", Err(Refused::Origin)),
            ("cross-site", Err(Refused::Origin)),
        ] {
            assert_eq!(
                check_with(Method::GET, &[OWN_HOST, ("sec-fetch-site", site)]),
                expected,
                "{site}"
            );
        }
    }
}
