//! Makes a unified diff from the text before a change and the text after it.

use std::time::{Duration, Instant};

use similar::{Algorithm, DiffOp, capture_diff_slices_deadline, group_diff_ops};

/// How many unchanged lines show around a change.
const CONTEXT: usize = 3;
/// How long the search for the shortest diff may take. After that a longer one has to do.
const LIMIT: Duration = Duration::from_millis(500);
const NO_LAST_NEWLINE: &str = "\\ No newline at end of file\n";

#[derive(Debug, PartialEq, Eq)]
pub(crate) struct UnifiedDiff {
    /// The parts that changed, each with its header. There are no file names in it.
    pub text: String,
    pub added: usize,
    pub removed: usize,
}

/// The numbers of the first line of each text. An agent may send a part of a file.
#[derive(Debug, Clone, Copy)]
pub(crate) struct FirstLines {
    pub old: i64,
    pub new: i64,
}

/// `None` stands for a file that is not there: a new one has no old text, and a deleted one no new text.
/// Gives `None` when nothing changed.
pub(crate) fn unified_diff(
    old: Option<&str>,
    new: Option<&str>,
    first: FirstLines,
) -> Option<UnifiedDiff> {
    let (mut old_text, mut new_text) = (
        old.unwrap_or_default().to_string(),
        new.unwrap_or_default().to_string(),
    );
    if old_text == new_text {
        return None;
    }
    // Two parts of a file that both stop before the end of a line differ in nothing there.
    if lacks_last_newline(&old_text) && lacks_last_newline(&new_text) {
        old_text.push('\n');
        new_text.push('\n');
    }
    let old_lines: Vec<&str> = old_text.split_inclusive('\n').collect();
    let new_lines: Vec<&str> = new_text.split_inclusive('\n').collect();
    let deadline = Some(Instant::now() + LIMIT);
    let operations =
        capture_diff_slices_deadline(Algorithm::Myers, &old_lines, &new_lines, deadline);

    let mut diff = UnifiedDiff {
        text: String::new(),
        added: 0,
        removed: 0,
    };
    for part in group_diff_ops(operations, CONTEXT) {
        diff.add_part(&part, &old_lines, &new_lines, first);
    }
    Some(diff)
}

impl UnifiedDiff {
    fn add_part(&mut self, part: &[DiffOp], old: &[&str], new: &[&str], first: FirstLines) {
        let (Some(start), Some(end)) = (part.first(), part.last()) else {
            return;
        };
        let old_range = start.old_range().start..end.old_range().end;
        let new_range = start.new_range().start..end.new_range().end;
        self.text.push_str(&format!(
            "@@ -{} +{} @@\n",
            place(first.old, old_range.start, old_range.len()),
            place(first.new, new_range.start, new_range.len()),
        ));
        for operation in part {
            if let DiffOp::Equal { .. } = operation {
                self.add_lines(' ', &old[operation.old_range()]);
                continue;
            }
            let removed = &old[operation.old_range()];
            let added = &new[operation.new_range()];
            self.add_lines('-', removed);
            self.add_lines('+', added);
            self.removed += removed.len();
            self.added += added.len();
        }
    }

    fn add_lines(&mut self, sign: char, lines: &[&str]) {
        for line in lines {
            self.text.push(sign);
            self.text.push_str(line);
            if lacks_last_newline(line) {
                self.text.push('\n');
                self.text.push_str(NO_LAST_NEWLINE);
            }
        }
    }
}

fn lacks_last_newline(text: &str) -> bool {
    !text.is_empty() && !text.ends_with('\n')
}

/// The start and the length in a part's header. With no lines, the start is the line before.
fn place(first: i64, start: usize, count: usize) -> String {
    let start = first + i64::try_from(start).unwrap_or(i64::MAX);
    match count {
        0 => format!("{},0", start - 1),
        _ => format!("{start},{count}"),
    }
}

#[cfg(test)]
mod tests {
    use proptest::prelude::*;

    use super::*;

    const WHOLE: FirstLines = FirstLines { old: 1, new: 1 };

    fn text(old: Option<&str>, new: Option<&str>, first: FirstLines) -> String {
        unified_diff(old, new, first).unwrap().text
    }

    #[test]
    fn a_new_and_a_deleted_file_have_one_side() {
        assert_eq!(
            text(None, Some("a\nb\n"), WHOLE),
            "@@ -0,0 +1,2 @@\n+a\n+b\n"
        );
        assert_eq!(text(Some("a\n"), None, WHOLE), "@@ -1,1 +0,0 @@\n-a\n");
        assert_eq!(unified_diff(None, Some(""), WHOLE), None);
        assert_eq!(unified_diff(Some("a"), Some("a"), WHOLE), None);
    }

    #[test]
    fn a_part_of_a_file_has_the_numbers_of_its_lines_in_the_file() {
        let first = FirstLines { old: 40, new: 43 };
        let part = text(Some("a\nb"), Some("a\nc\nb"), first);
        assert_eq!(part, "@@ -40,2 +43,3 @@\n a\n+c\n b\n");
    }

    #[test]
    fn a_lost_last_newline_is_a_change() {
        assert_eq!(
            text(Some("a\n"), Some("a"), WHOLE),
            "@@ -1,1 +1,1 @@\n-a\n+a\n\\ No newline at end of file\n"
        );
    }

    /// Makes the new text from the old one and the diff, the way a reader of the diff has to.
    fn apply(old: &str, diff: &str) -> String {
        let old_lines: Vec<&str> = old.split_inclusive('\n').collect();
        let mut new = String::new();
        let mut taken = 0;
        let mut lines = diff.split_inclusive('\n').peekable();
        while let Some(line) = lines.next() {
            if let Some(header) = line.strip_prefix("@@ -") {
                let (place, _) = header.split_once(' ').unwrap();
                let (start, count) = place.split_once(',').unwrap();
                let start: usize = start.parse().unwrap();
                // With no old lines in the part, it goes after the line it names.
                let until = if count == "0" { start } else { start - 1 };
                new.extend(old_lines[taken..until].iter().copied());
                taken = until;
                continue;
            }
            let (sign, rest) = line.split_at(1);
            let has_no_newline = lines.next_if(|next| next.starts_with('\\')).is_some();
            let rest = if has_no_newline {
                rest.trim_end_matches('\n')
            } else {
                rest
            };
            if sign != "+" {
                assert_eq!(old_lines[taken], rest);
                taken += 1;
            }
            if sign != "-" {
                new.push_str(rest);
            }
        }
        new.extend(old_lines[taken..].iter().copied());
        new
    }

    /// Lines that repeat, so that a diff has more than one way to go. Some look like a part of a diff.
    fn any_text() -> impl Strategy<Value = String> {
        let line = prop_oneof![
            Just("a"),
            Just("b"),
            Just(""),
            Just("é\r"),
            Just("-- c"),
            Just("@@ -1,1 +1,1 @@"),
            Just("\\ d"),
        ];
        proptest::collection::vec(line, 0..40)
            .prop_map(|lines| lines.iter().map(|line| format!("{line}\n")).collect())
    }

    proptest! {
        #[test]
        fn the_diff_turns_the_old_text_into_the_new_one(old in any_text(), new in any_text(), cut in any::<bool>()) {
            let new = if cut { new.trim_end_matches('\n').to_string() } else { new };
            match unified_diff(Some(&old), Some(&new), WHOLE) {
                None => prop_assert_eq!(old, new),
                Some(diff) => {
                    prop_assert_eq!(apply(&old, &diff.text), new);
                    prop_assert!(diff.added + diff.removed > 0);
                }
            }
        }
    }
}
