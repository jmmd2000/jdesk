//! Files that an agent makes for the user to look at.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use serde_json::{Map, Number, Value};
use ts_rs::TS;

use crate::attachment::{as_text, image_type};

/// A file in a chat's artefacts folder. Each content it has had is an `ArtefactVersion`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
pub struct Artefact {
    pub id: String,
    pub chat_id: String,
    /// The path from the chat's artefacts folder.
    pub path: String,
    pub kind: ArtefactKind,
    /// Whether the scripts of an HTML artefact run, in every version of it. They do until the user turns them off.
    pub scripts_allowed: bool,
    /// What the user last filled in on an HTML artefact, in any version of it.
    pub answers: Option<Answers>,
    /// The answers that last went to the chat in a message.
    pub sent_answers: Option<Answers>,
    pub created_at: i64,
    pub change: i64,
    pub extra: Map<String, Value>,
}

/// What the user filled in on a page, by the names that the page gave.
pub type Answers = BTreeMap<String, Answer>;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(untagged)]
pub enum Answer {
    YesOrNo(bool),
    Number(#[ts(type = "number")] Number),
    Text(String),
    Texts(Vec<String>),
}

const MOST_ANSWERS: usize = 200;
/// In bytes of JSON.
const LARGEST_ANSWERS: usize = 8 * 1024;

/// Whether the answers are few and short enough to keep.
pub fn answers_fit(answers: &Answers) -> bool {
    let size = serde_json::to_vec(answers).map(|json| json.len());
    answers.len() <= MOST_ANSWERS && size.is_ok_and(|size| size <= LARGEST_ANSWERS)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum ArtefactKind {
    Markdown,
    Image,
    Text,
    Html,
    Other,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
pub struct ArtefactVersion {
    pub id: String,
    pub artefact_id: String,
    /// The turn that ran when the file changed. Null when none did.
    pub turn_id: Option<String>,
    /// The version's place among those of its artefact, from 1.
    pub position: i64,
    pub content_hash: String,
    pub size: i64,
    /// When the file changed.
    pub seen_at: i64,
    pub change: i64,
    pub extra: Map<String, Value>,
}

/// An image is known by its bytes. A name tells one text from another.
pub fn kind_of(path: &str, bytes: &[u8]) -> ArtefactKind {
    if image_type(bytes).is_some() {
        return ArtefactKind::Image;
    }
    if as_text(bytes).is_none() {
        return ArtefactKind::Other;
    }
    let name = path.rsplit('/').next().unwrap_or(path);
    let ending = name.rsplit_once('.').map(|(_, ending)| ending);
    match ending.map(str::to_lowercase).as_deref() {
        Some("md" | "markdown") => ArtefactKind::Markdown,
        Some("html" | "htm") => ArtefactKind::Html,
        _ => ArtefactKind::Text,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_bytes_come_before_the_name() {
        for (path, bytes, expected) in [
            ("a.html", b"GIF89a".as_slice(), ArtefactKind::Image),
            ("a.png", b"<p>", ArtefactKind::Text),
            ("a.png", b"\0\x01", ArtefactKind::Other),
            ("a.html", b"\xff\xfe<", ArtefactKind::Other),
            ("notes/A.HTML", b"<p>", ArtefactKind::Html),
            ("a.md", b"", ArtefactKind::Markdown),
            ("page.html/readme", b"text", ArtefactKind::Text),
            ("drawing.svg", b"<svg/>", ArtefactKind::Text),
        ] {
            assert_eq!(kind_of(path, bytes), expected, "{path}");
        }
    }
}
