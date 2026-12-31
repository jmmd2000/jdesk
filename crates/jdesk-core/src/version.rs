//! The version that a program prints of itself.

use std::fmt::{self, Display, Formatter};

/// The three numbers of a version. A word after them, such as `-beta.1`, is passed over.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Version {
    major: u64,
    minor: u64,
    patch: u64,
}

impl Version {
    /// Finds the version in a text such as `2.1.355 (Claude Code)` or `codex-cli 0.180.0`.
    pub fn find(text: &str) -> Option<Version> {
        text.split_whitespace().find_map(Version::parse)
    }

    fn parse(word: &str) -> Option<Version> {
        let numbers = word.split(['-', '+']).next()?;
        let mut parts = numbers.split('.').map(|part| part.parse().ok());
        let version = Version {
            major: parts.next()??,
            minor: parts.next()??,
            patch: parts.next()??,
        };
        parts.next().is_none().then_some(version)
    }
}

impl Display for Version {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        write!(formatter, "{}.{}.{}", self.major, self.minor, self.patch)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_the_version_in_what_each_program_prints() {
        for (text, expected) in [
            ("2.1.355 (Claude Code)", Some("2.1.355")),
            ("codex-cli 0.180.0\n", Some("0.180.0")),
            ("codex-cli 0.181.0-alpha.3", Some("0.181.0")),
            ("needs node 26", None),
            ("1.2", None),
            ("", None),
        ] {
            let found = Version::find(text).map(|version| version.to_string());
            assert_eq!(found.as_deref(), expected, "{text}");
        }
    }

    #[test]
    fn compares_by_number_and_not_by_text() {
        let version = |text| Version::find(text).unwrap();
        assert!(version("2.1.99") < version("2.1.327"));
        assert!(version("0.166.0") < version("0.180.0"));
        assert!(version("10.0.0") > version("9.9.9"));
    }
}
