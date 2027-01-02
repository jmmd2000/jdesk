//! What the window does with each address that a page wants to open.

use url::Url;

/// The host that Tauri gives to the window's own pages on Windows.
pub const OWN_HOST: &str = "tauri.localhost";
/// The page that is shown while the window looks for the helper.
const START_PAGE: &str = "/";

#[derive(Debug, PartialEq, Eq)]
pub enum Destination {
    /// The window.
    Window,
    /// The window, which then looks for the helper. "Try again" and a step back from the interface lead here.
    StartPage,
    /// The default browser.
    Browser,
    /// Not opened at all.
    Nowhere,
}

/// `helper_port` is the port of the helper that the window is signed in to. No other port of this computer may
/// be the window's page, so a page that an agent made stays in its frame or goes to the browser.
pub fn destination(url: &Url, helper_port: Option<u16>) -> Destination {
    let is_web = matches!(url.scheme(), "http" | "https");
    if !is_web {
        return Destination::Nowhere;
    }
    if url.host_str() == Some(OWN_HOST) {
        return if url.path() == START_PAGE {
            Destination::StartPage
        } else {
            Destination::Window
        };
    }
    if is_interface(url, helper_port) {
        Destination::Window
    } else {
        Destination::Browser
    }
}

/// Where a request for a new window opens from the current window.
pub fn new_window_destination(url: &Url, helper_port: Option<u16>) -> Destination {
    match destination(url, helper_port) {
        Destination::Window if is_interface(url, helper_port) => Destination::Window,
        Destination::Browser => Destination::Browser,
        _ => Destination::Nowhere,
    }
}

/// Whether this is a page of the helper that the window is signed in to.
pub fn is_interface(url: &Url, helper_port: Option<u16>) -> bool {
    url.scheme() == "http"
        && url.host_str() == Some("127.0.0.1")
        && url.port().is_some()
        && url.port() == helper_port
}

#[cfg(test)]
mod tests {
    use super::*;

    fn destination_of(address: &str) -> Destination {
        destination(&Url::parse(address).unwrap(), Some(4820))
    }

    #[test]
    fn only_the_helper_and_the_windows_own_pages_open_in_the_window() {
        for address in [
            "http://127.0.0.1:4820/",
            "http://127.0.0.1:4820/chat/one#two",
            "http://tauri.localhost/problem.html#title=one",
        ] {
            assert_eq!(destination_of(address), Destination::Window, "{address}");
        }
        for address in [
            "http://127.0.0.1:4830/page",
            "https://127.0.0.1:4820/",
            "http://127.0.0.1/",
            "http://localhost:4820/",
            "http://127.0.0.1:4820@example.com/",
            "http://tauri.localhost.example.com/",
            "https://example.com/",
        ] {
            assert_eq!(destination_of(address), Destination::Browser, "{address}");
        }
    }

    #[test]
    fn new_window_requests_keep_helper_links_in_the_window() {
        for (address, expected) in [
            (
                "http://127.0.0.1:18420/chat/garden?message=two#work",
                Destination::Window,
            ),
            ("https://example.com/guide", Destination::Browser),
            ("http://127.0.0.1:18421/preview", Destination::Browser),
            ("http://tauri.localhost/", Destination::Nowhere),
            ("http://tauri.localhost/problem.html", Destination::Nowhere),
            ("about:blank", Destination::Nowhere),
        ] {
            let url = Url::parse(address).unwrap();
            assert_eq!(
                new_window_destination(&url, Some(18420)),
                expected,
                "{address}"
            );
        }
    }

    #[test]
    fn with_no_helper_yet_no_port_of_this_computer_opens_in_the_window() {
        let url = Url::parse("http://127.0.0.1:4820/").unwrap();
        assert_eq!(destination(&url, None), Destination::Browser);
    }

    #[test]
    fn an_address_that_is_not_of_the_web_starts_no_program() {
        for address in [
            "file:///C:/Windows/System32/cmd.exe",
            "ms-settings:privacy",
            "javascript:alert(1)",
            "data:text/html,page",
            "about:blank",
        ] {
            assert_eq!(destination_of(address), Destination::Nowhere, "{address}");
        }
    }

    #[test]
    fn the_start_page_is_told_apart_from_the_interface() {
        assert_eq!(
            destination_of("http://tauri.localhost/"),
            Destination::StartPage
        );
    }
}
