//! The edit to `.wslconfig` that turns off WSL's idle shutdown, and the way back.

use serde::{Deserialize, Serialize};

const KEY: &str = "vmIdleTimeout";
const NOTE: &str = "# Added by jdesk. `jdesk uninstall` removes it.";

/// One edit: `inserted` went in where `replaced` was.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Change {
    inserted: String,
    replaced: String,
}

/// The file's text with the idle shutdown off. `None` when the file already turns it off.
///
/// WSL ignores the case of names and uses the first of two equal keys.
pub fn turn_idle_shutdown_off(text: &str) -> Option<(String, Change)> {
    let newline = if text.contains("\r\n") { "\r\n" } else { "\n" };
    let block = format!("{NOTE}{newline}{KEY}=-1");

    let mut in_section = false;
    let mut after_header = None;
    let mut line_start = 0;
    for line in text.split_inclusive('\n') {
        let line_end = line_start + line.len();
        let content = line.trim_end_matches(['\r', '\n']);
        let trimmed = content.trim_start_matches('\u{feff}').trim();
        if trimmed.starts_with('[') {
            in_section = is_section(trimmed);
            if in_section && after_header.is_none() {
                after_header = Some(line_end);
            }
        } else if in_section && let Some(value) = value_of_key(trimmed) {
            if value.parse::<i32>().is_ok_and(|number| number < 0) {
                return None;
            }
            let content_end = line_start + content.len();
            return Some(replace(text, line_start, content_end, block));
        }
        line_start = line_end;
    }

    let Some(position) = after_header else {
        let gap = if text.is_empty() || text.ends_with('\n') {
            ""
        } else {
            newline
        };
        let section = format!("{gap}[wsl2]{newline}{block}{newline}");
        return Some(replace(text, text.len(), text.len(), section));
    };
    let inserted = if text[..position].ends_with('\n') {
        format!("{block}{newline}")
    } else {
        format!("{newline}{block}")
    };
    Some(replace(text, position, position, inserted))
}

/// Takes the edit back and keeps everything else, including edits made since.
/// `None` when the inserted lines are no longer there as they were written.
pub fn undo(text: &str, change: &Change) -> Option<String> {
    text.contains(&change.inserted)
        .then(|| text.replacen(&change.inserted, &change.replaced, 1))
}

fn replace(text: &str, start: usize, end: usize, inserted: String) -> (String, Change) {
    let result = format!("{}{inserted}{}", &text[..start], &text[end..]);
    let replaced = text[start..end].to_string();
    (result, Change { inserted, replaced })
}

fn is_section(header: &str) -> bool {
    header
        .trim_start_matches('[')
        .split(']')
        .next()
        .is_some_and(|name| name.trim().eq_ignore_ascii_case("wsl2"))
}

/// The value on a `vmIdleTimeout=value # comment` line. `None` for any other line.
fn value_of_key(line: &str) -> Option<&str> {
    let (name, value) = line.split_once('=')?;
    if !name.trim().eq_ignore_ascii_case(KEY) {
        return None;
    }
    let value = value.split('#').next().unwrap_or_default();
    Some(value.trim())
}

#[cfg(test)]
mod tests {
    use proptest::prelude::*;

    use super::*;

    #[test]
    fn adds_the_key_to_the_section_and_keeps_the_rest() {
        let text = "[wsl2]\nmemory=8GB\n\n[experimental]\nsparseVhd=true";
        let (edited, _) = turn_idle_shutdown_off(text).unwrap();
        assert_eq!(
            edited,
            format!(
                "[wsl2]\n{NOTE}\nvmIdleTimeout=-1\nmemory=8GB\n\n[experimental]\nsparseVhd=true"
            )
        );
    }

    #[test]
    fn adds_the_section_when_there_is_none() {
        let (edited, _) = turn_idle_shutdown_off("[experimental]\r\nsparseVhd=true\r\n").unwrap();
        assert_eq!(
            edited,
            format!("[experimental]\r\nsparseVhd=true\r\n[wsl2]\r\n{NOTE}\r\nvmIdleTimeout=-1\r\n")
        );
        let (edited, _) = turn_idle_shutdown_off("").unwrap();
        assert_eq!(edited, format!("[wsl2]\n{NOTE}\nvmIdleTimeout=-1\n"));
    }

    #[test]
    fn replaces_another_value_and_leaves_a_negative_one() {
        let text = "[WSL2]\nVMIdleTimeout = 60000 # a minute\nmemory=8GB\n";
        let (edited, change) = turn_idle_shutdown_off(text).unwrap();
        assert_eq!(
            edited,
            format!("[WSL2]\n{NOTE}\nvmIdleTimeout=-1\nmemory=8GB\n")
        );
        assert_eq!(undo(&edited, &change).unwrap(), text);

        assert_eq!(
            turn_idle_shutdown_off("[wsl2]\nvmIdleTimeout=-1 # mine\n"),
            None
        );
    }

    #[test]
    fn a_key_in_another_section_or_a_comment_does_not_count() {
        for text in [
            "[wsl2]\n#vmIdleTimeout=-1\n",
            "[general]\nvmIdleTimeout=-1\n",
        ] {
            assert!(turn_idle_shutdown_off(text).is_some());
        }
    }

    #[test]
    fn undo_keeps_later_edits_and_gives_up_when_its_lines_were_changed() {
        let (edited, change) = turn_idle_shutdown_off("[wsl2]\nmemory=8GB\n").unwrap();
        let later = edited.replace("8GB", "12GB");
        assert_eq!(undo(&later, &change).unwrap(), "[wsl2]\nmemory=12GB\n");

        let changed = edited.replace("-1", "5000");
        assert_eq!(undo(&changed, &change), None);
    }

    fn config_text() -> impl Strategy<Value = String> {
        let line = prop_oneof![
            Just("[wsl2]".to_string()),
            Just("  [WSL2] # main".to_string()),
            Just("[experimental]".to_string()),
            Just("vmIdleTimeout=60000".to_string()),
            Just("vmidletimeout = 0".to_string()),
            Just("# vmIdleTimeout=-1".to_string()),
            Just(String::new()),
            "[a-zA-Z# =\\\\é]{0,12}",
        ];
        let ending = prop_oneof![Just("\n"), Just("\r\n")];
        (
            prop::collection::vec((line, ending), 0..12),
            any::<bool>(),
            any::<bool>(),
        )
            .prop_map(|(lines, has_mark, ends_with_newline)| {
                let mut text = if has_mark { "\u{feff}" } else { "" }.to_string();
                for (line, ending) in lines {
                    text.push_str(&line);
                    text.push_str(ending);
                }
                if !ends_with_newline {
                    text = text.trim_end_matches(['\r', '\n']).to_string();
                }
                text
            })
    }

    proptest! {
        #[test]
        fn undo_gives_back_the_exact_text(text in config_text()) {
            if let Some((edited, change)) = turn_idle_shutdown_off(&text) {
                prop_assert_eq!(undo(&edited, &change), Some(text));
            }
        }

        #[test]
        fn an_edited_file_needs_no_second_edit(text in config_text()) {
            if let Some((edited, _)) = turn_idle_shutdown_off(&text) {
                prop_assert_eq!(turn_idle_shutdown_off(&edited), None);
            }
        }
    }
}
