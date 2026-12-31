//! The way back from an edit to `.wslconfig` that an older install made to turn off WSL's idle shutdown.

use serde::{Deserialize, Serialize};

/// One edit: `inserted` went in where `replaced` was.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Change {
    inserted: String,
    replaced: String,
}

/// Takes the edit back and keeps everything else, including edits made since.
/// `None` when the inserted lines are no longer there as they were written.
pub fn undo(text: &str, change: &Change) -> Option<String> {
    text.contains(&change.inserted)
        .then(|| text.replacen(&change.inserted, &change.replaced, 1))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn undo_keeps_later_edits_and_gives_up_when_its_lines_were_changed() {
        let block = "# Added by jdesk.\nvmIdleTimeout=-1";
        let edited = format!("[wsl2]\n{block}\nmemory=8GB\n");
        let added = Change {
            inserted: format!("{block}\n"),
            replaced: String::new(),
        };
        let later = edited.replace("8GB", "12GB");
        assert_eq!(undo(&later, &added).unwrap(), "[wsl2]\nmemory=12GB\n");
        assert_eq!(undo(&edited.replace("-1", "5000"), &added), None);

        let changed = Change {
            inserted: block.to_string(),
            replaced: "vmIdleTimeout=60000".to_string(),
        };
        let before = "[wsl2]\nvmIdleTimeout=60000\nmemory=8GB\n";
        assert_eq!(undo(&edited, &changed).unwrap(), before);
    }
}
