//! What a log may say. A log can be shown to others, so an error goes in without the parts that name a file, a folder or a
//! chat of the user's, or that repeat what an agent said.

use std::path::Path;

use jdesk_store::StoreError;

use crate::acp::AgentError;
use crate::backup_folder::FolderRefusal;
use crate::chats::{ChatError, ChildError};
use crate::error::HelperError;
use crate::windows::PowerShellError;

/// The folders whose next part is a user's name, in Linux, in Windows and in Windows as WSL shows it.
const USER_FOLDERS: [&str; 4] = ["/home/", "/mnt/c/Users/", ":\\Users\\", ":/Users/"];
const LONGEST_USER_NAME: usize = 64;

/// The home folder and the name of the user, which stay out of every log.
#[derive(Debug, Default)]
pub struct Hidden {
    home: Option<String>,
    user: Option<String>,
}

impl Hidden {
    pub fn read() -> Hidden {
        let variable = |name| std::env::var(name).ok().filter(|value| !value.is_empty());
        Hidden {
            home: variable("HOME").filter(|home| home != "/"),
            user: variable("USER").filter(|user| user != "root"),
        }
    }

    pub fn hide(&self, text: &str) -> String {
        let mut text = match &self.home {
            Some(home) => text.replace(home, "~"),
            None => text.to_string(),
        };
        for folder in USER_FOLDERS {
            text = hide_user_folder(&text, folder);
        }
        match &self.user {
            Some(user) => replace_word(&text, user, "user"),
            None => text,
        }
    }
}

/// Puts `~` in place of each user's folder in `parent`.
fn hide_user_folder(text: &str, parent: &str) -> String {
    let mut parts = text.split(parent);
    let mut hidden = parts.next().unwrap_or_default().to_string();
    for part in parts {
        // A name in Windows can have a space, so a space ends it only when no separator does.
        let separator = part.find(['/', '\\']);
        let end = separator.filter(|end| *end <= LONGEST_USER_NAME);
        let end = end.or(part.find([' ', '"', '\n'])).unwrap_or(part.len());
        // The letter of the drive.
        if parent.starts_with(':') {
            hidden.pop();
        }
        hidden.push('~');
        hidden.push_str(&part[end..]);
    }
    hidden
}

/// Replaces a word that stands by itself, in any case.
fn replace_word(text: &str, word: &str, other: &str) -> String {
    let is_in_word = |letter: char| letter.is_alphanumeric();
    let mut replaced = String::new();
    let mut rest = text;
    while !rest.is_empty() {
        let end = rest.find(|letter| !is_in_word(letter));
        let (found, after) = rest.split_at(end.unwrap_or(rest.len()));
        let is_word = found.eq_ignore_ascii_case(word);
        replaced.push_str(if is_word { other } else { found });
        let between = after.find(is_in_word).unwrap_or(after.len());
        replaced.push_str(&after[..between]);
        rest = &after[between..];
    }
    replaced
}

/// Cuts out what stands between the first quote and the last. An error quotes the value that it is about.
pub fn without_quoted(text: &str) -> String {
    let mut text = text.to_string();
    for quote in ['"', '`'] {
        let (first, last) = (text.find(quote), text.rfind(quote));
        if let (Some(first), Some(last)) = (first, last)
            && first < last
        {
            text = format!("{}…{}", &text[..=first], &text[last..]);
        }
    }
    text
}

/// An error in the words that a log may have. `data` is the data folder.
pub trait LogWords {
    fn log_words(&self, data: &Path) -> String;
}

/// Names a file in the data folder by the part that jdesk named itself, and no other file.
fn place_of(path: &Path, data: &Path) -> String {
    let Ok(inside) = path.strip_prefix(data) else {
        return "a file outside the data folder".to_string();
    };
    let mut parts = inside.iter();
    let Some(first) = parts.next() else {
        return "the data folder".to_string();
    };
    let first = first.to_string_lossy();
    match parts.next() {
        Some(_) => format!("a file in {first}"),
        None => first.into_owned(),
    }
}

impl<Reason: LogWords> LogWords for &Reason {
    fn log_words(&self, data: &Path) -> String {
        (*self).log_words(data)
    }
}

/// The helper's own words.
impl LogWords for String {
    fn log_words(&self, _data: &Path) -> String {
        without_quoted(self)
    }
}

impl LogWords for std::io::Error {
    fn log_words(&self, _data: &Path) -> String {
        without_quoted(&self.to_string())
    }
}

impl LogWords for tokio::task::JoinError {
    fn log_words(&self, _data: &Path) -> String {
        without_quoted(&self.to_string())
    }
}

impl LogWords for PowerShellError {
    fn log_words(&self, _data: &Path) -> String {
        self.to_string()
    }
}

impl LogWords for StoreError {
    fn log_words(&self, data: &Path) -> String {
        match self {
            StoreError::Io {
                action,
                path,
                source,
            } => format!("could not {action} {}: {source}", place_of(path, data)),
            StoreError::BadTrace { line, source, .. } => {
                let source = without_quoted(&source.to_string());
                format!("line {line} of a trace can't be read: {source}")
            }
            StoreError::UnknownTier(_) => "the data folder has no tier".to_string(),
            StoreError::WipeRefused(_) => "refusing to wipe a folder".to_string(),
            other => without_quoted(&other.to_string()),
        }
    }
}

impl LogWords for HelperError {
    fn log_words(&self, data: &Path) -> String {
        match self {
            HelperError::Store(error) => error.log_words(data),
            HelperError::Io {
                action,
                path,
                source,
            } => format!("could not {action} {}: {source}", place_of(path, data)),
            // What it printed can name any file.
            HelperError::Command { command, reason } => {
                let program = command.split(' ').next().unwrap_or_default();
                let status = reason.split(". ").next().unwrap_or_default();
                format!("{program} failed: {}", without_quoted(status))
            }
            HelperError::NoBackupFolder(_) => "the backup folder isn't there".to_string(),
            HelperError::BackupFolder { reason, .. } => {
                format!("the folder can't be the backup folder: {reason}")
            }
            HelperError::NoInterface(_) => "there is no built interface".to_string(),
            HelperError::NoAdapters(_) => "there are no adapters".to_string(),
            HelperError::BadServerList(path) => {
                let place = place_of(path, data);
                format!("the list of MCP servers in {place} can't be understood")
            }
            other => without_quoted(&other.to_string()),
        }
    }
}

impl LogWords for FolderRefusal {
    fn log_words(&self, data: &Path) -> String {
        match self {
            FolderRefusal::Helper(error) => error.log_words(data),
            other => without_quoted(&other.to_string()),
        }
    }
}

impl LogWords for AgentError {
    fn log_words(&self, data: &Path) -> String {
        match self {
            AgentError::Refused { what, .. } => format!("the agent refused {what}"),
            AgentError::NotTrusted(_) => {
                "the folder would make the agent run something".to_string()
            }
            AgentError::Helper(error) => {
                format!("jdesk could not start the agent: {}", error.log_words(data))
            }
            other => without_quoted(&other.to_string()),
        }
    }
}

impl LogWords for ChatError {
    fn log_words(&self, data: &Path) -> String {
        match self {
            ChatError::FolderMissing(_) => "the chat's folder is gone".to_string(),
            ChatError::ChatNotSummedUp { .. } => "a chat was not summed up".to_string(),
            ChatError::OptionRefused { option, .. } => {
                format!("the agent did not take the {}", option.name())
            }
            ChatError::AgentFailed(_) => "the agent failed".to_string(),
            ChatError::Agent(error) => error.log_words(data),
            ChatError::Helper(error) => error.log_words(data),
            other => without_quoted(&other.to_string()),
        }
    }
}

impl LogWords for ChildError {
    fn log_words(&self, data: &Path) -> String {
        match self {
            ChildError::Chat(error) => error.log_words(data),
            other => without_quoted(&other.to_string()),
        }
    }
}

impl LogWords for agent_client_protocol::Error {
    fn log_words(&self, _data: &Path) -> String {
        format!("error {}", i32::from(self.code))
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use super::*;

    #[test]
    fn the_home_folder_and_the_name_of_the_user_are_hidden_wherever_they_stand() {
        let hidden = Hidden {
            home: Some("/data/people/heron".to_string()),
            user: Some("heron".to_string()),
        };
        for (text, expected) in [
            (
                "found node at /data/people/heron/bin/node",
                "found node at ~/bin/node",
            ),
            ("in /home/someone/lists", "in ~/lists"),
            ("in /home/someone", "in ~"),
            (
                r"C:\Users\Some One\AppData\x.log is gone",
                r"~\AppData\x.log is gone",
            ),
            ("/mnt/c/Users/Someone/x.log", "~/x.log"),
            ("Heron's file, herons and é", "user's file, herons and é"),
        ] {
            assert_eq!(hidden.hide(text), expected);
        }
    }

    #[test]
    fn an_error_names_no_file_folder_or_value_of_the_user() {
        let data = Path::new("/data/jdesk_test");
        let gone = || std::io::Error::other("gone");
        let bad_value = serde_json::from_str::<u32>(r#""garnet \"heron\" kept""#).unwrap_err();
        let errors: [&dyn LogWords; 8] = [
            &HelperError::io("read", Path::new("/work/garnet/heron: a.txt"))(gone()),
            &HelperError::io("read", &data.join("artefacts/1/garnet.html"))(gone()),
            &HelperError::Protocol(bad_value),
            &HelperError::Command {
                command: "git -C /work/garnet status".to_string(),
                reason: "exit status: 128. fatal: garnet".to_string(),
            },
            &ChatError::FolderMissing(PathBuf::from("/work/garnet")),
            &ChatError::ChatNotSummedUp {
                title: "garnet".to_string(),
                reason: "heron".to_string(),
            },
            &ChatError::Agent(AgentError::Refused {
                what: "to open the session".to_string(),
                reason: "garnet".to_string(),
            }),
            &ChatError::UnknownOption("garnet".to_string()),
        ];
        for error in errors {
            let words = error.log_words(data);
            assert!(
                !words.contains("garnet") && !words.contains("heron"),
                "{words}"
            );
        }
        let own = HelperError::io("open", &data.join("jdesk.sqlite"))(gone());
        assert_eq!(own.log_words(data), "could not open jdesk.sqlite: gone");
    }
}
