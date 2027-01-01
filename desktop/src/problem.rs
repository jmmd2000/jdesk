//! Why the window can't show jdesk, in the words that the user sees.

use url::Url;
use url::form_urlencoded::Serializer;

use crate::computer::Computer;
use crate::links::OWN_HOST;

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum Problem {
    #[error("Windows has no WSL")]
    NoWsl,
    #[error("WSL has no Linux")]
    NoLinux { details: String },
    #[error("WSL doesn't work")]
    WslFailed { details: String },
    #[error("systemd is off in WSL")]
    NoSystemd,
    #[error("WSL has no Node")]
    NoNode,
    #[error("Node in WSL is too old")]
    OldNode { details: String },
    #[error("WSL can't start Windows programs")]
    NoWindowsPrograms,
    #[error("The adapters didn't arrive")]
    NotFetched { details: String },
    #[error("A chat is working")]
    ChatWorks,
    #[error("jdesk wasn't {}", if *is_update { "updated" } else { "installed" })]
    NotSetUp { is_update: bool, details: String },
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
const NODE: &str = "https://nodejs.org/en/download";
const SYSTEMD: &str = "https://learn.microsoft.com/windows/wsl/systemd";
/// What wsl.exe says in every language when there is no distro.
const NO_LINUX_CODE: &str = "WSL_E_DEFAULT_DISTRO_NOT_FOUND";

/// What the page of a problem shows.
#[derive(Debug)]
pub struct Notice {
    pub title: String,
    pub advice: &'static str,
    /// What to run, or the address to read. Empty when there is nothing to run.
    pub command: &'static str,
    /// What the failed program said. Empty when it said nothing.
    pub details: String,
}

impl Notice {
    /// The address of the page, with the texts after the `#`. The page has no command to ask for them. `can_keep` is for
    /// an update that stopped, when the helper that is there can be opened as it is.
    pub fn page(&self, can_keep: bool) -> Result<Url, url::ParseError> {
        let mut texts = Serializer::new(String::new());
        texts
            .append_pair("title", &self.title)
            .append_pair("advice", self.advice)
            .append_pair("command", self.command)
            .append_pair("details", &self.details);
        if can_keep {
            texts.append_pair("keep", "");
        }
        Url::parse(&format!(
            "http://{OWN_HOST}/problem.html#{}",
            texts.finish()
        ))
    }
}

impl Problem {
    /// Why wsl.exe failed, from what it said.
    pub fn of_wsl(computer: &impl Computer, details: String) -> Problem {
        if details.contains(NO_LINUX_CODE) {
            return Problem::NoLinux { details };
        }
        if !computer.has_wsl() {
            return Problem::NoWsl;
        }
        Problem::WslFailed { details }
    }

    pub fn notice(&self) -> Notice {
        let (advice, command) = match self {
            Problem::NoWsl => (
                "jdesk runs in WSL. Run this in PowerShell and restart Windows if it asks.",
                "wsl --install",
            ),
            Problem::NoLinux { .. } => (
                "jdesk runs in a Linux in WSL. Run this in PowerShell to add Ubuntu.",
                "wsl --install",
            ),
            Problem::WslFailed { .. } => {
                ("Run this in PowerShell to see how WSL is.", "wsl --status")
            }
            Problem::NoSystemd => (
                "jdesk is a systemd service. This page says how to turn it on.",
                SYSTEMD,
            ),
            Problem::NoNode => (
                "The adapters of Claude and Codex need Node 22.13 or newer. Install it in WSL.",
                NODE,
            ),
            Problem::OldNode { .. } => (
                "The adapters of Claude and Codex need Node 22.13 or newer. Update it in WSL.",
                NODE,
            ),
            Problem::NoWindowsPrograms => (
                "Run this in PowerShell. It closes everything in WSL.",
                "wsl --shutdown",
            ),
            Problem::NotFetched { .. } => ("npm didn't send them. Check the connection.", ""),
            Problem::ChatWorks => (
                "The update would stop it. Wait for the chat, or open jdesk as it is.",
                "",
            ),
            Problem::NotSetUp { .. } => ("These are the last lines of the install.", ""),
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
            Problem::NoWsl
            | Problem::NoSystemd
            | Problem::NoNode
            | Problem::NoWindowsPrograms
            | Problem::ChatWorks
            | Problem::WrongAddress => String::new(),
            Problem::NoLinux { details }
            | Problem::WslFailed { details }
            | Problem::OldNode { details }
            | Problem::NotFetched { details }
            | Problem::NotSetUp { details, .. }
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
        let page = problem.notice().page(false).unwrap();
        assert_eq!(page.path(), "/problem.html");

        let texts = page.fragment().unwrap();
        let found = form_urlencoded::parse(texts.as_bytes()).find(|(name, _)| name == "details");
        assert_eq!(found.unwrap().1, details);
    }
}
