//! Hides secrets in text that is about to be sent somewhere.

use std::borrow::Cow;
use std::sync::LazyLock;

use regex::Regex;
use serde_json::Value;

/// What a client looks for to show where a secret was.
const HIDDEN: &str = "[secret hidden]";

/// Each pattern, and what takes its place. The order counts: a whole key goes before the parts of one.
static PATTERNS: LazyLock<Vec<(Regex, String)>> = LazyLock::new(|| {
    [
        (
            r"-----BEGIN [A-Z ]*PRIVATE KEY-----[\s\S]*?(?:-----END [A-Z ]*PRIVATE KEY-----|\z)",
            HIDDEN.to_string(),
        ),
        // The password in an address.
        (r"(://[^\s/:@]*:)[^\s/@]+@", format!("${{1}}{HIDDEN}@")),
        // Tokens that say what they are by how they start.
        (
            r"\b(?:sk-[\w-]{16,}|gh[pousr]_\w{20,}|github_pat_\w{20,}|glpat-[\w-]{16,}|xox[abeprs]-[\w-]{10,}|npm_\w{20,}|(?:AKIA|ASIA)[A-Z0-9]{16}|AIza[\w-]{30,}|eyJ[\w-]{8,}\.[\w-]{8,}\.[\w-]*)",
            HIDDEN.to_string(),
        ),
        (
            r"(?i)\b(bearer|basic)\s+[\w.~+/=-]{12,}",
            format!("${{1}} {HIDDEN}"),
        ),
        // A value with a name such as `API_KEY=` or `"password": ` in front. A mark in the value counts as a part of it.
        (
            r#"(?i)([\w-]*(?:password|passwd|secret|token|api[_-]?key|private[_-]?key)[\w-]*["']?\s*[:=]\s*)(?:"[^"\n]+"|'[^'\n]+'|(?:\[secret hidden\]|[^\s,;"'])+)"#,
            format!("${{1}}{HIDDEN}"),
        ),
    ]
    .into_iter()
    .map(|(pattern, shown)| (Regex::new(pattern).expect("the pattern is fixed"), shown))
    .collect()
});

/// The text with each secret that can be told by its shape or its name replaced. Text that has been through it already
/// stays the same.
pub fn hide_secrets(text: &str) -> String {
    let mut text = Cow::Borrowed(text);
    for (pattern, shown) in PATTERNS.iter() {
        if let Cow::Owned(hidden) = pattern.replace_all(&text, shown) {
            text = Cow::Owned(hidden);
        }
    }
    text.into_owned()
}

/// Secrets whose text is known. It has no `Debug`, so that none can be printed by mistake.
#[derive(Clone, Default)]
pub struct KnownSecrets {
    /// Every way a secret can be written in a line, the longest first.
    forms: Vec<String>,
}

impl KnownSecrets {
    pub fn new<'a>(secrets: impl IntoIterator<Item = &'a str>) -> KnownSecrets {
        let mut forms: Vec<String> = secrets.into_iter().flat_map(forms).collect();
        // A secret can be a part of another one.
        forms.sort_by_key(|form| std::cmp::Reverse(form.len()));
        forms.dedup();
        KnownSecrets { forms }
    }

    /// The same with one more.
    pub fn with(self, secret: &str) -> KnownSecrets {
        let mut forms = [self.forms, forms(secret)].concat();
        forms.sort_by_key(|form| std::cmp::Reverse(form.len()));
        KnownSecrets { forms }
    }

    /// The text with each of the secrets replaced. A line of JSON stays a line of JSON.
    pub fn hide<'a>(&self, text: &'a str) -> Cow<'a, str> {
        let mut text = Cow::Borrowed(text);
        for form in &self.forms {
            if text.contains(form.as_str()) {
                text = Cow::Owned(text.replace(form.as_str(), HIDDEN));
            }
        }
        text
    }
}

/// A text as it is, and as it stands in JSON. An agent may put JSON inside the text of other JSON, so that is done more
/// than once. A Go program also writes three characters more as codes.
fn forms(secret: &str) -> Vec<String> {
    const DEEPEST: usize = 3;
    let mut forms = vec![secret.to_string()];
    let mut text = secret.to_string();
    for _ in 0..DEEPEST {
        let quoted = Value::from(text).to_string();
        text = quoted[1..quoted.len() - 1].to_string();
        let from_go = text
            .replace('&', "\\u0026")
            .replace('<', "\\u003c")
            .replace('>', "\\u003e");
        forms.extend([text.clone(), from_go]);
    }
    forms
}

/// How many secrets were hidden in a text.
pub fn count_hidden(text: &str) -> usize {
    text.matches(HIDDEN).count()
}

#[cfg(test)]
mod tests {
    use proptest::prelude::*;
    use serde_json::json;

    use super::*;

    /// Put together here, so that no line of this file looks like a secret.
    fn secrets() -> Vec<(String, &'static str)> {
        let body = "a1B2c3D4e5F6g7H8i9J0k1L2m3N4o5P6";
        vec![
            (format!("sk-{body}"), body),
            (format!("ghp_{body}"), body),
            (format!("https://someone:{body}@example.com/list"), body),
            (format!("Authorization: Bearer {body}"), body),
            (format!("NOTES_TOKEN={body}"), body),
            (format!("\"password\": \"{body} and more\""), body),
            (
                format!(
                    "-----BEGIN {} KEY-----\n{body}\n-----END {} KEY-----",
                    "PRIVATE", "PRIVATE"
                ),
                body,
            ),
            // The text was cut before the end of the key.
            (
                format!("-----BEGIN RSA {} KEY-----\n{body}", "PRIVATE"),
                body,
            ),
        ]
    }

    proptest! {
        #[test]
        fn no_secret_is_left_wherever_it_stands(
            index in 0usize..8,
            before in "[a-z .,\n]{0,40}",
            after in "[a-z .,\n]{0,40}",
        ) {
            let (secret, body) = secrets()[index].clone();
            let hidden = hide_secrets(&format!("{before} {secret} {after}"));
            prop_assert!(!hidden.contains(body), "{hidden}");
            prop_assert_eq!(count_hidden(&hidden), 1);
            prop_assert_eq!(hide_secrets(&hidden), hidden);
        }
    }

    proptest! {
        #[test]
        fn a_known_secret_leaves_a_line_of_json_that_can_be_read(
            secret in "[ -~]{8,30}",
            before in "[ -~]{0,20}",
            after in "[ -~]{0,20}",
        ) {
            let known = KnownSecrets::new([secret.as_str()]);
            let line = json!({ "text": format!("{before}{secret}{after}") }).to_string();
            let from_go = line.replace('&', "\\u0026").replace('<', "\\u003c").replace('>', "\\u003e");
            let nested = json!({ "text": line }).to_string();
            for line in [line, from_go, nested] {
                let hidden: Value = serde_json::from_str(&known.hide(&line)).unwrap();
                let text = hidden["text"].as_str().unwrap();
                prop_assert!(text.contains(HIDDEN), "{text}");
            }
        }
    }

    #[test]
    fn a_secret_inside_another_one_leaves_none_of_it() {
        let known = KnownSecrets::new(["abcdefgh", "abcdefgh-and-more"]);
        assert_eq!(known.hide("x abcdefgh-and-more y"), format!("x {HIDDEN} y"));
        assert_eq!(known.hide("nothing here"), "nothing here");
    }

    #[test]
    fn a_secret_inside_a_named_value_leaves_nothing_behind() {
        let (key, _) = &secrets()[0];
        let hidden = hide_secrets(&format!("NOTES_TOKEN=one:{key}:two is set"));
        assert_eq!(hidden, format!("NOTES_TOKEN={HIDDEN} is set"));
    }

    #[test]
    fn leaves_ordinary_text_as_it_is() {
        for text in [
            "The basic list has three tokens of rain.",
            "Open http://127.0.0.1:4820/list and look.",
            "fn token(count: usize) -> usize { count }",
            "git@example.com:team/lists.git",
        ] {
            assert_eq!(hide_secrets(text), text);
        }
    }
}
