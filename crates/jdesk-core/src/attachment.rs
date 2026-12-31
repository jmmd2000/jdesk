//! The images and text files that go with a prompt.

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use ts_rs::TS;

/// No file can be larger than an image can be.
pub const LARGEST_IMAGE: usize = 5 * 1024 * 1024;
/// An agent reads the whole of a text file, so a long one would fill the chat.
pub const LARGEST_TEXT: usize = 256 * 1024;

/// A content file with the name it has for the user.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct Attachment {
    /// The SHA-256 of the bytes, as 64 lowercase hexadecimal digits.
    pub hash: String,
    pub name: String,
    pub mime_type: String,
    pub size: i64,
}

/// Why a file can't go with a prompt. The text follows the file's name.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum BadFile {
    #[error("is empty")]
    Empty,
    #[error("is larger than 5 MB")]
    TooLarge,
    #[error("is larger than 256 KB, the limit for text")]
    TextTooLarge,
    #[error("is not an image or a text file")]
    WrongKind,
}

/// The type of an image that every agent takes, from its first bytes. `None` for anything else.
pub fn image_type(bytes: &[u8]) -> Option<&'static str> {
    if bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
        return Some("image/png");
    }
    if bytes.starts_with(b"\xff\xd8\xff") {
        return Some("image/jpeg");
    }
    if bytes.starts_with(b"GIF87a") || bytes.starts_with(b"GIF89a") {
        return Some("image/gif");
    }
    if bytes.starts_with(b"RIFF") && bytes.get(8..12) == Some(b"WEBP") {
        return Some("image/webp");
    }
    None
}

/// The largest image that an MCP server can have.
pub const LARGEST_SERVER_IMAGE: usize = 1024 * 1024;

/// Why a file can't be the image of an MCP server.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum BadServerImage {
    #[error("the image is larger than 1 MB")]
    TooLarge,
    #[error("the file is not a PNG, JPEG, WebP or GIF image")]
    WrongKind,
}

/// Whether a file can be the image of an MCP server. It is read from the bytes. An SVG is refused, because it can hold
/// scripts.
pub fn check_server_image(bytes: &[u8]) -> Result<(), BadServerImage> {
    if image_type(bytes).is_none() {
        return Err(BadServerImage::WrongKind);
    }
    if bytes.len() > LARGEST_SERVER_IMAGE {
        return Err(BadServerImage::TooLarge);
    }
    Ok(())
}

/// The bytes as text. `None` when they are not UTF-8, or hold a zero, which no text file does.
pub fn as_text(bytes: &[u8]) -> Option<&str> {
    let text = std::str::from_utf8(bytes).ok()?;
    (!text.contains('\0')).then_some(text)
}

/// The type of a file that may go with a prompt. It is read from the bytes, because a name can be wrong.
pub fn check_file(bytes: &[u8]) -> Result<&'static str, BadFile> {
    if bytes.is_empty() {
        return Err(BadFile::Empty);
    }
    if bytes.len() > LARGEST_IMAGE {
        return Err(BadFile::TooLarge);
    }
    if let Some(image) = image_type(bytes) {
        return Ok(image);
    }
    if as_text(bytes).is_none() {
        return Err(BadFile::WrongKind);
    }
    if bytes.len() > LARGEST_TEXT {
        return Err(BadFile::TextTooLarge);
    }
    Ok("text/plain")
}

/// A prompt's text file as a block of ACP content. The name is part of an address, so it is written as one.
pub fn text_block(name: &str, text: &str) -> Value {
    json!({ "type": "resource", "resource": {
        "uri": format!("attachment:///{}", percent_encoded(name)),
        "mimeType": "text/plain",
        "text": text,
    }})
}

pub fn image_block(mime_type: &str, base64: &str) -> Value {
    json!({ "type": "image", "mimeType": mime_type, "data": base64 })
}

fn percent_encoded(name: &str) -> String {
    let mut encoded = String::new();
    for byte in name.bytes() {
        if byte.is_ascii_alphanumeric() || b"-_.~".contains(&byte) {
            encoded.push(char::from(byte));
        } else {
            encoded.push_str(&format!("%{byte:02X}"));
        }
    }
    encoded
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_file_is_known_by_its_bytes() {
        for (bytes, expected) in [
            (b"\x89PNG\r\n\x1a\nrest".as_slice(), Ok("image/png")),
            (b"\xff\xd8\xff\xe0", Ok("image/jpeg")),
            (b"GIF89a", Ok("image/gif")),
            (b"RIFF\x04\0\0\0WEBPVP8 ", Ok("image/webp")),
            (b"RIFF\x04\0\0\0WAVEfmt ", Err(BadFile::WrongKind)),
            (b"RIFF", Ok("text/plain")),
            ("<svg>é</svg>".as_bytes(), Ok("text/plain")),
            (b"", Err(BadFile::Empty)),
            (b"PK\x03\x04\0", Err(BadFile::WrongKind)),
            (b"\xe9t\xe9", Err(BadFile::WrongKind)),
        ] {
            assert_eq!(check_file(bytes), expected, "{bytes:?}");
        }
    }

    #[test]
    fn text_has_a_lower_limit_than_an_image() {
        let text = |size: usize| vec![b'a'; size];
        assert_eq!(check_file(&text(LARGEST_TEXT)), Ok("text/plain"));
        assert_eq!(
            check_file(&text(LARGEST_TEXT + 1)),
            Err(BadFile::TextTooLarge)
        );
        let image = |size: usize| {
            let mut bytes = b"GIF89a".to_vec();
            bytes.resize(size, 0);
            bytes
        };
        assert_eq!(check_file(&image(LARGEST_IMAGE)), Ok("image/gif"));
        assert_eq!(
            check_file(&image(LARGEST_IMAGE + 1)),
            Err(BadFile::TooLarge)
        );
    }

    #[test]
    fn only_a_small_image_can_be_that_of_a_server() {
        let mut image = b"\x89PNG\r\n\x1a\n".to_vec();
        image.resize(LARGEST_SERVER_IMAGE, 0);
        assert_eq!(check_server_image(&image), Ok(()));
        image.push(0);
        assert_eq!(check_server_image(&image), Err(BadServerImage::TooLarge));
        let svg = b"<svg xmlns=\"http://www.w3.org/2000/svg\"/>".as_slice();
        for bytes in [svg, b"", b"\x89PNG", b"RIFF\x04\0\0\0WAVE"] {
            assert_eq!(check_server_image(bytes), Err(BadServerImage::WrongKind));
        }
    }

    #[test]
    fn a_name_can_not_change_the_address_it_is_in() {
        let block = text_block("../a b?#\"é\n.md", "text");
        assert_eq!(
            block["resource"]["uri"],
            "attachment:///..%2Fa%20b%3F%23%22%C3%A9%0A.md"
        );
    }
}
