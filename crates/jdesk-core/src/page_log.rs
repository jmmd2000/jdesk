//! What a page tells of its failures and its slow moments, for the helper's log.
//!
//! A page holds chats, and a log can be shown to others. So a line is made only of words that are listed here, of numbers,
//! and of the names of jdesk's own files.

use std::fmt::{self, Display, Formatter};

use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// How many lines a page may send at once.
pub const MOST_PAGE_LINES: usize = 20;
/// How many lines of one page go in the log in a minute.
pub const PAGE_LINES_A_MINUTE: usize = 60;
const MOST_PLACES: usize = 3;
const LONGEST_FILE: usize = 160;
const LONGEST_BUILD: usize = 40;

/// The page that a line is from.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct PageSource {
    /// The build of the interface, in digits and the letters a to f.
    pub build: String,
    pub browser: Browser,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct Browser {
    pub name: BrowserName,
    /// The first number of its version.
    pub version: u32,
}

/// The window of jdesk is Edge too.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
pub enum BrowserName {
    Chrome,
    Edge,
    Firefox,
    Safari,
    #[serde(rename = "another browser")]
    Other,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct PageLine {
    /// When it happened first, in UTC milliseconds.
    pub at: i64,
    pub page: PageKind,
    pub event: PageEvent,
    /// How often it happened since it was last told.
    pub count: u32,
}

/// The address of a page, without the chat that is in it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
pub enum PageKind {
    #[serde(rename = "/")]
    Home,
    #[serde(rename = "/desk")]
    Desk,
    #[serde(rename = "/new")]
    NewChat,
    #[serde(rename = "/chat")]
    Chat,
    #[serde(rename = "/chat/changes")]
    Changes,
    #[serde(rename = "/chat/answers")]
    Answers,
    #[serde(rename = "/outside")]
    Outside,
    #[serde(rename = "/artefacts")]
    Artefacts,
    #[serde(rename = "/archive")]
    Archive,
    #[serde(rename = "/search")]
    Search,
    #[serde(rename = "/settings")]
    Settings,
    #[serde(rename = "another page")]
    Other,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum PageEvent {
    Error {
        from: ErrorSource,
        name: ErrorName,
        /// Null for a text that is not the browser's own.
        words: Option<BrowserWords>,
        /// Where the code was, the innermost place first.
        places: Vec<CodePlace>,
    },
    NotLoaded {
        what: LoadedKind,
        /// Null for a file that is not one of jdesk's own.
        file: Option<String>,
    },
    SocketClosed {
        code: u16,
    },
    SocketBack {
        after_milliseconds: u64,
    },
    SlowRequest {
        method: String,
        milliseconds: u64,
    },
    /// From the start of the load to the first list of chats.
    SlowOpening {
        milliseconds: u64,
    },
}

/// How an error came to light. The last ones are of the parts of the page that go on after a failure.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
pub enum ErrorSource {
    #[serde(rename = "an error that nothing caught")]
    Uncaught,
    #[serde(rename = "a promise that nothing caught")]
    Promise,
    #[serde(rename = "the page could not start")]
    Start,
    #[serde(rename = "a page could not be opened")]
    Navigation,
    #[serde(rename = "a request of an agent could not be drawn")]
    RequestCard,
    #[serde(rename = "the chats could not be loaded")]
    Chats,
    #[serde(rename = "a chat could not be loaded")]
    Chat,
    #[serde(rename = "an older page of a chat could not be loaded")]
    OlderPage,
    #[serde(rename = "a part of a chat could not be loaded")]
    ChatPart,
    #[serde(rename = "the artefacts could not be loaded")]
    Artefacts,
    #[serde(rename = "the layout could not be loaded")]
    Layout,
    #[serde(rename = "the missed changes could not be loaded")]
    MissedChanges,
    #[serde(rename = "a message of the helper is not valid")]
    Message,
    #[serde(rename = "a row of the helper is not valid")]
    Row,
}

/// The types of errors that a line can name.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
pub enum ErrorName {
    TypeError,
    ReferenceError,
    RangeError,
    SyntaxError,
    URIError,
    EvalError,
    AggregateError,
    ChunkLoadError,
    AbortError,
    TimeoutError,
    NetworkError,
    NotAllowedError,
    NotFoundError,
    InvalidStateError,
    QuotaExceededError,
    SecurityError,
    ZodError,
    RequestError,
    ConnectionLostError,
    Error,
    #[serde(rename = "another error")]
    Other,
}

/// What browsers say themselves, without the value or the name that follows.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
pub enum BrowserWords {
    #[serde(rename = "Cannot read properties of undefined")]
    ReadOfUndefined,
    #[serde(rename = "Cannot read properties of null")]
    ReadOfNull,
    #[serde(rename = "Cannot set properties of undefined")]
    SetOfUndefined,
    #[serde(rename = "Cannot set properties of null")]
    SetOfNull,
    #[serde(rename = "is not a function")]
    NotAFunction,
    #[serde(rename = "is not a constructor")]
    NotAConstructor,
    #[serde(rename = "is not defined")]
    NotDefined,
    #[serde(rename = "is not iterable")]
    NotIterable,
    #[serde(rename = "Cannot access a variable before initialization")]
    BeforeInitialisation,
    #[serde(rename = "Assignment to constant variable")]
    ConstantAssigned,
    #[serde(rename = "Illegal invocation")]
    IllegalInvocation,
    #[serde(rename = "Converting circular structure to JSON")]
    CircularStructure,
    #[serde(rename = "Failed to fetch dynamically imported module")]
    PartNotFetched,
    #[serde(rename = "Failed to fetch")]
    NotFetched,
    #[serde(rename = "Maximum call stack size exceeded")]
    StackExceeded,
    #[serde(rename = "Invalid array length")]
    ArrayLength,
    #[serde(rename = "Invalid time value")]
    TimeValue,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum LoadedKind {
    Script,
    Style,
    Font,
    Picture,
}

/// A place in one of jdesk's own scripts.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct CodePlace {
    pub file: String,
    pub line: u32,
    pub column: u32,
}

#[derive(Debug, PartialEq, Eq, thiserror::Error)]
pub enum BadPageLine {
    #[error("a page sends from 1 to {MOST_PAGE_LINES} lines at once")]
    Number,
    #[error("a build is named in digits and the letters a to f")]
    Build,
    #[error("a line can name only a file of jdesk's own")]
    File,
    #[error("a line has {MOST_PLACES} places at most")]
    Places,
    #[error("the helper has no such method")]
    Method,
}

impl PageSource {
    pub fn check(&self) -> Result<(), BadPageLine> {
        let is_hex = |byte: u8| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte);
        let is_named = (1..=LONGEST_BUILD).contains(&self.build.len());
        if is_named && self.build.bytes().all(is_hex) {
            Ok(())
        } else {
            Err(BadPageLine::Build)
        }
    }
}

pub fn check_page_lines(lines: &[PageLine], methods: &[&str]) -> Result<(), BadPageLine> {
    if !(1..=MOST_PAGE_LINES).contains(&lines.len()) {
        return Err(BadPageLine::Number);
    }
    lines.iter().try_for_each(|line| line.check(methods))
}

impl PageLine {
    fn check(&self, methods: &[&str]) -> Result<(), BadPageLine> {
        match &self.event {
            PageEvent::Error { places, .. } if places.len() > MOST_PLACES => {
                Err(BadPageLine::Places)
            }
            PageEvent::Error { places, .. } => {
                let mut files = places.iter().map(|place| &place.file);
                files.try_for_each(|file| check_file(file))
            }
            PageEvent::NotLoaded {
                file: Some(file), ..
            } => check_file(file),
            PageEvent::SlowRequest { method, .. } if !methods.contains(&method.as_str()) => {
                Err(BadPageLine::Method)
            }
            _ => Ok(()),
        }
    }

    /// Whether it is about time, so that how busy the PC is says something of it.
    pub fn is_slow_moment(&self) -> bool {
        matches!(
            self.event,
            PageEvent::SlowRequest { .. } | PageEvent::SlowOpening { .. }
        )
    }
}

/// A built script, style, font or picture, one of the sources in development, or the page that starts the app.
fn check_file(file: &str) -> Result<(), BadPageLine> {
    let is_plain = |byte: u8| byte.is_ascii_alphanumeric() || b"/._-@+[]".contains(&byte);
    let is_own = file == "/" || file.starts_with("/_app/") || file.starts_with("/src/");
    if is_own && file.len() <= LONGEST_FILE && file.bytes().all(is_plain) {
        Ok(())
    } else {
        Err(BadPageLine::File)
    }
}

impl Display for PageSource {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        let Browser { name, version } = &self.browser;
        write!(
            formatter,
            "{} {version}, build {}",
            word_of(name),
            self.build
        )
    }
}

impl Display for PageLine {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        write!(formatter, "{}: {}", word_of(&self.page), self.event)?;
        if self.count > 1 {
            write!(formatter, ", {} times", self.count)?;
        }
        Ok(())
    }
}

impl Display for PageEvent {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        match self {
            PageEvent::Error {
                from,
                name,
                words,
                places,
            } => {
                write!(formatter, "{}, {}", word_of(from), word_of(name))?;
                if let Some(words) = words {
                    write!(formatter, " \"{}\"", word_of(words))?;
                }
                for (index, place) in places.iter().enumerate() {
                    let start = if index == 0 { " at" } else { ", from" };
                    let CodePlace { file, line, column } = place;
                    write!(formatter, "{start} {file}:{line}:{column}")?;
                }
                Ok(())
            }
            PageEvent::NotLoaded { what, file } => {
                write!(formatter, "a {} did not load", word_of(what))?;
                match file {
                    Some(file) => write!(formatter, ", {file}"),
                    None => Ok(()),
                }
            }
            PageEvent::SocketClosed { code } => {
                write!(formatter, "the connection closed with code {code}")
            }
            PageEvent::SocketBack { after_milliseconds } => {
                write!(formatter, "connected again after {after_milliseconds} ms")
            }
            PageEvent::SlowRequest {
                method,
                milliseconds,
            } => write!(formatter, "slow request {method}: {milliseconds} ms"),
            PageEvent::SlowOpening { milliseconds } => write!(
                formatter,
                "slow opening: {milliseconds} ms to the first list of chats"
            ),
        }
    }
}

/// The name of a value as the API has it.
fn word_of(value: &impl Serialize) -> String {
    match serde_json::to_value(value) {
        Ok(serde_json::Value::String(word)) => word,
        _ => String::new(),
    }
}

#[cfg(test)]
mod tests {
    use serde_json::{Value, json};

    use super::*;

    fn line(event: &Value) -> Result<PageLine, serde_json::Error> {
        serde_json::from_value(json!({ "at": 1, "page": "/chat", "event": event, "count": 3 }))
    }

    #[test]
    fn a_line_says_what_happened_and_where() {
        let place =
            |line: u32| json!({ "file": "/_app/immutable/a.js", "line": line, "column": 7 });
        let error = json!({
            "kind": "error", "from": "an error that nothing caught", "name": "TypeError",
            "words": "is not a function", "places": [place(1), place(2)],
        });
        let line = line(&error).unwrap();
        assert_eq!(line.check(&[]), Ok(()));
        assert_eq!(
            line.to_string(),
            "/chat: an error that nothing caught, TypeError \"is not a function\" at /_app/immutable/a.js:1:7, from /_app/immutable/a.js:2:7, 3 times"
        );
    }

    #[test]
    fn a_text_of_a_page_has_no_way_into_a_line() {
        let marker = "garnet";
        let error = |field: &str, value: Value| {
            let mut error = json!({
                "kind": "error", "from": "an error that nothing caught", "name": "Error", "words": null, "places": [],
            });
            error[field] = value;
            line(&error)
        };
        for field in ["from", "name", "words"] {
            assert!(error(field, json!(marker)).is_err(), "{field}");
        }
        for file in [
            "/chat/garnet",
            "/work/garnet.js",
            "/_app/garnet heron",
            "https://example.com/_app/",
            "/_app/\ngarnet",
        ] {
            let places = json!([{ "file": file, "line": 1, "column": 1 }]);
            let with_place = error("places", places).unwrap();
            assert_eq!(with_place.check(&[]), Err(BadPageLine::File), "{file}");
            let not_loaded = json!({ "kind": "not_loaded", "what": "style", "file": file });
            let not_loaded = line(&not_loaded).unwrap();
            assert_eq!(not_loaded.check(&[]), Err(BadPageLine::File), "{file}");
        }
        let slow = json!({ "kind": "slow_request", "method": marker, "milliseconds": 1200 });
        let slow = line(&slow).unwrap();
        assert_eq!(slow.check(&["chats.list"]), Err(BadPageLine::Method));
        let source = PageSource {
            build: marker.to_string(),
            browser: Browser {
                name: BrowserName::Edge,
                version: 143,
            },
        };
        assert_eq!(source.check(), Err(BadPageLine::Build));
    }

    #[test]
    fn a_page_sends_a_few_lines_at_once() {
        let one = line(&json!({ "kind": "socket_closed", "code": 1006 })).unwrap();
        let lines = |number: usize| vec![one.clone(); number];
        assert_eq!(check_page_lines(&lines(MOST_PAGE_LINES), &[]), Ok(()));
        for number in [0, MOST_PAGE_LINES + 1] {
            let checked = check_page_lines(&lines(number), &[]);
            assert_eq!(checked, Err(BadPageLine::Number));
        }
    }
}
