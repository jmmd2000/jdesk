//! Why the window can't show jdesk, in the words that the user sees.

use url::Url;
use url::form_urlencoded::Serializer;

use crate::links::OWN_HOST;

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum Problem {
    #[error("Windows has no WSL")]
    NoWsl,
    #[error("WSL doesn't work")]
    WslFailed { details: String },
    #[error("The helper isn't installed")]
    NotInstalled { details: String },
    #[error("The helper doesn't start")]
    DidNotStart { details: String },
    #[error("The helper gave an address the window can't use")]
    WrongAddress,
    #[error("Windows can't reach the helper")]
    OutOfReach { port: u16 },
}

/// Where the README says how to install jdesk.
const INSTALLING: &str = "https://github.com/jmmd2000/jdesk#installing";

/// What the page of a problem shows.
#[derive(Debug)]
pub struct Notice {
    pub title: String,
    pub advice: &'static str,
    /// What to run, or the address to read.
    pub command: &'static str,
    /// What the failed program said. Empty when it said nothing.
    pub details: String,
}

impl Notice {
    /// The address of the page, with the texts after the `#`. The page has no command to ask for them.
    pub fn page(&self) -> Result<Url, url::ParseError> {
        let texts = Serializer::new(String::new())
            .append_pair("title", &self.title)
            .append_pair("advice", self.advice)
            .append_pair("command", self.command)
            .append_pair("details", &self.details)
            .finish();
        Url::parse(&format!("http://{OWN_HOST}/problem.html#{texts}"))
    }
}

impl Problem {
    pub fn notice(&self) -> Notice {
        let (advice, command) = match self {
            Problem::NoWsl => (
                "The helper runs in WSL. Run this in PowerShell to install it, then install the helper.",
                "wsl --install",
            ),
            Problem::WslFailed { .. } => {
                ("Run this in PowerShell to see how WSL is.", "wsl --status")
            }
            Problem::NotInstalled { .. } => (
                "Install the helper in WSL, in the default distribution. This page says how.",
                INSTALLING,
            ),
            Problem::DidNotStart { .. } => (
                "Run this in a WSL terminal to see why.",
                "journalctl --user -u jdesk.service -n 50",
            ),
            Problem::WrongAddress => (
                "The window and the helper may be of different versions. Install both from the same release. This page says how.",
                INSTALLING,
            ),
            Problem::OutOfReach { .. } => (
                "The helper runs in WSL, and its address doesn't answer in Windows. Run this in a WSL terminal to check the helper.",
                "JDESK_INSTANCE=daily jdesk status",
            ),
        };
        Notice {
            title: self.to_string(),
            advice,
            command,
            details: self.details(),
        }
    }

    fn details(&self) -> String {
        match self {
            Problem::NoWsl | Problem::WrongAddress => String::new(),
            Problem::WslFailed { details }
            | Problem::NotInstalled { details }
            | Problem::DidNotStart { details } => details.clone(),
            Problem::OutOfReach { port } => format!("http://127.0.0.1:{port}"),
        }
    }
}

#[cfg(test)]
mod tests {
    use url::form_urlencoded;

    use super::*;

    #[test]
    fn a_text_reaches_the_page_as_it_was() {
        let details = "<b>one</b> & two=2#three\n\u{2018}four\u{2019} 100%+";
        let problem = Problem::WslFailed {
            details: details.to_string(),
        };
        let page = problem.notice().page().unwrap();
        assert_eq!(page.path(), "/problem.html");

        let texts = page.fragment().unwrap();
        let found = form_urlencoded::parse(texts.as_bytes()).find(|(name, _)| name == "details");
        assert_eq!(found.unwrap().1, details);
    }
}
