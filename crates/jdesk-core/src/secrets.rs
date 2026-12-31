//! Hides secrets in text that is about to be sent somewhere.

use std::sync::LazyLock;

use regex::Regex;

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
    let mut text = text.to_string();
    for (pattern, shown) in PATTERNS.iter() {
        text = pattern.replace_all(&text, shown).into_owned();
    }
    text
}

/// How many secrets were hidden in a text.
pub fn count_hidden(text: &str) -> usize {
    text.matches(HIDDEN).count()
}

#[cfg(test)]
mod tests {
    use proptest::prelude::*;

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
