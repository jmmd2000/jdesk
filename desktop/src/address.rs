//! The start address that `jdesk open` prints.

use url::{Host, Url};

use crate::place::Place;

const TOKEN_LENGTH: usize = 64;

/// A start address of the helper. It holds a token that signs the window in once, so it is never shown or logged.
#[derive(Clone, PartialEq, Eq)]
pub struct StartAddress {
    url: Url,
    port: u16,
}

impl StartAddress {
    /// Reads what `jdesk open` printed. `None` for anything but the helper's own form,
    /// `http://127.0.0.1:<port>/start?token=<64 hexadecimal digits>`.
    pub fn read(printed: &str) -> Option<StartAddress> {
        let url = Url::parse(printed.trim()).ok()?;
        let port = url.port()?;
        let token = url.query()?.strip_prefix("token=")?;
        let is_token = token.len() == TOKEN_LENGTH
            && token.chars().all(|character| character.is_ascii_hexdigit());
        let is_helper = url.scheme() == "http"
            && url.host() == Some(Host::Ipv4(std::net::Ipv4Addr::LOCALHOST))
            && url.username().is_empty()
            && url.password().is_none()
            && url.path() == "/start"
            && url.fragment().is_none();
        (is_token && is_helper).then_some(StartAddress { url, port })
    }

    /// The address to open, which leads to `place` once it has signed the window in.
    pub fn url_to(&self, place: Option<&Place>) -> Url {
        let mut url = self.url.clone();
        if let Some(place) = place {
            url.query_pairs_mut().append_pair("to", place.path());
        }
        url
    }

    pub fn port(&self) -> u16 {
        self.port
    }
}

/// Leaves the token out, so a failed test or a panic can't print it.
impl std::fmt::Debug for StartAddress {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(formatter, "StartAddress(port {})", self.port)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_address_that_the_helper_prints() {
        let token = "0a".repeat(32);
        let printed = format!("http://127.0.0.1:4820/start?token={token}\n");
        let address = StartAddress::read(&printed).unwrap();
        assert_eq!(address.port(), 4820);
        assert_eq!(address.url_to(None).as_str(), printed.trim());
        let place = Place::read("jdesk://open/chat/a-1");
        let query = format!("token={token}&to=%2Fchat%2Fa-1");
        assert_eq!(address.url_to(place.as_ref()).query(), Some(query.as_str()));
        assert!(!format!("{address:?}").contains(&token));
    }

    #[test]
    fn refuses_every_address_that_is_not_the_helpers_own() {
        let token = "0a".repeat(32);
        for printed in [
            String::new(),
            "jdesk".to_string(),
            format!("https://127.0.0.1:4820/start?token={token}"),
            format!("http://localhost:4820/start?token={token}"),
            format!("http://127.0.0.2:4820/start?token={token}"),
            format!("http://[::1]:4820/start?token={token}"),
            format!("http://example.com:4820/start?token={token}"),
            format!("http://127.0.0.1.example.com:4820/start?token={token}"),
            format!("http://127.0.0.1:4820@example.com/start?token={token}"),
            format!("http://user@127.0.0.1:4820/start?token={token}"),
            format!("http://127.0.0.1/start?token={token}"),
            format!("http://127.0.0.1:4820/?token={token}"),
            format!("http://127.0.0.1:4820/start/../other?token={token}"),
            format!("http://127.0.0.1:4820/start?token={token}#more"),
            format!("http://127.0.0.1:4820/start?token={token}&more=1"),
            format!("http://127.0.0.1:4820/start?token={token}\nhttp://example.com"),
            "http://127.0.0.1:4820/start?token=".to_string(),
            "http://127.0.0.1:4820/start?token=0a0a".to_string(),
            format!("http://127.0.0.1:4820/start?token={}", "zz".repeat(32)),
            format!("file:///start?token={token}"),
        ] {
            assert_eq!(StartAddress::read(&printed), None, "{printed}");
        }
    }
}
