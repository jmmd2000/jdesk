//! The page that a click on an alert asks for.

use url::Url;

const LONGEST_ID: usize = 64;

/// The Desk or a chat, as a path of the interface.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Place(String);

impl Place {
    /// Reads `jdesk://open/desk` or `jdesk://open/chat/<id>`. Any program and any web page can send the window a link,
    /// so every other one is `None`.
    pub fn read(link: &str) -> Option<Place> {
        let path = link.strip_prefix("jdesk://open")?;
        let is_id = |id: &str| {
            (1..=LONGEST_ID).contains(&id.len())
                && id
                    .bytes()
                    .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-')
        };
        let is_place = path == "/desk" || path.strip_prefix("/chat/").is_some_and(is_id);
        is_place.then(|| Place(path.to_string()))
    }

    /// The page that is open now, asked to go to this place. Only the fragment changes, so the page isn't loaded
    /// again and keeps what is typed in it.
    pub fn asked_of(&self, page: &Url) -> Url {
        let mut asked = page.clone();
        asked.set_fragment(Some(&format!("open={}", self.0)));
        asked
    }

    pub fn path(&self) -> &str {
        &self.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_desk_and_a_chat_and_nothing_else() {
        for path in ["/desk", "/chat/0f3a-11"] {
            let place = Place::read(&format!("jdesk://open{path}"));
            assert_eq!(place.unwrap().path(), path);
        }
        for link in [
            "",
            "jdesk://open",
            "jdesk://open/",
            "jdesk://open/settings",
            "jdesk://open/chat/",
            "jdesk://open/chat/..",
            "jdesk://open/chat/a/b",
            "jdesk://open/chat/a?b=c",
            "jdesk://open/chat/a#b",
            "jdesk://open/chat/a%2Fb",
            "jdesk://open@example.com/desk",
            "http://127.0.0.1:4820/desk",
            "--flag",
        ] {
            assert_eq!(Place::read(link), None, "{link}");
        }
        assert_eq!(
            Place::read(&format!("jdesk://open/chat/{}", "a".repeat(65))),
            None
        );
    }

    #[test]
    fn a_page_is_asked_in_its_fragment_only() {
        let place = Place::read("jdesk://open/chat/a-1").unwrap();
        let page = Url::parse("http://127.0.0.1:4820/chat/b?call=2").unwrap();
        assert_eq!(
            place.asked_of(&page).as_str(),
            "http://127.0.0.1:4820/chat/b?call=2#open=/chat/a-1"
        );
    }
}
