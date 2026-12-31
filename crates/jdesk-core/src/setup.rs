//! Where each agent keeps what its user has set up, and what is read of its instructions.

/// What an agent's set-up is read from, as paths from the home folder.
#[derive(Debug, Clone, Copy)]
pub struct SetupFiles {
    /// The files that can hold the user's own instructions. The first that is there counts.
    pub instructions: &'static [&'static str],
    /// The folders with the user's own skills. A skill is a folder there with a `SKILL.md`.
    pub skills: &'static [&'static str],
}

/// The path in a line that pulls in another file, such as `@notes/style.md`. Only a Markdown file counts, so that no other
/// kind of file is ever opened for one.
pub fn imported_file(line: &str) -> Option<&str> {
    let path = line.trim().strip_prefix('@')?;
    let is_one_path = !path.contains(char::is_whitespace);
    (is_one_path && path.ends_with(".md")).then_some(path)
}

/// Whether two texts say the same. Empty lines and spaces at the end of a line don't count.
pub fn is_same_text(one: &str, other: &str) -> bool {
    let lines = |text: &str| -> Vec<String> {
        text.lines()
            .map(|line| line.trim_end().to_string())
            .filter(|line| !line.is_empty())
            .collect()
    };
    lines(one) == lines(other)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_markdown_file_on_a_line_of_its_own_is_pulled_in() {
        let path = "~/notes/style.md";
        assert_eq!(imported_file("  @~/notes/style.md "), Some(path));
        for line in [
            "@auth.json",
            "@.env",
            "See @a.md",
            "@a.md and more",
            "me@a.md",
        ] {
            assert_eq!(imported_file(line), None, "{line}");
        }
    }

    #[test]
    fn empty_lines_make_no_difference_between_two_texts() {
        assert!(is_same_text("# Boats\n\nRow.  \n", "# Boats\nRow."));
        assert!(!is_same_text("Row.", "Sail."));
    }
}
