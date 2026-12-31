//! The copies of Claude Code and Codex that came with the adapters of an older version.

use std::fs;
use std::path::Path;

use super::files;
use super::places::Places;
use crate::error::HelperError;

/// Each starts the name of a package that holds an agent for one kind of PC.
const PACKAGES: [(&str, &str); 2] = [
    ("@anthropic-ai", "claude-agent-sdk-"),
    ("@openai", "codex-"),
];

/// Deletes the previous adapters when they have copies of the agents in them. Call it once the new helper runs.
pub fn remove(places: &Places) -> Result<(), HelperError> {
    let packages = places.previous_adapters.join("node_modules");
    let has_copies = PACKAGES
        .iter()
        .any(|(scope, start)| has_package(&packages.join(scope), start));
    if has_copies {
        files::remove_folder_if_present(&places.previous_adapters)?;
        println!(
            "Deleted the older copies of Claude Code and Codex. jdesk uses the installed ones"
        );
    }
    Ok(())
}

fn has_package(scope: &Path, start: &str) -> bool {
    let Ok(entries) = fs::read_dir(scope) else {
        return false;
    };
    entries
        .flatten()
        .any(|entry| entry.file_name().to_string_lossy().starts_with(start))
}
