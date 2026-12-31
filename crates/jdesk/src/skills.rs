//! The user's own skills, for an agent that does not say which of its commands they are.
//!
//! A skill is a folder, and its name is the command's. Only the names are read. No file in a skill is opened.

use std::collections::BTreeSet;
use std::fs;
use std::path::Path;

use jdesk_core::agent::Agent;
use jdesk_core::change::Change;
use jdesk_core::chat::Event;
use jdesk_core::options::{SlashCommand, mark_own_skills};

/// Marks the commands in an event that are skills of the user's own.
pub fn mark_in_event(event: &mut Event, agent: &dyn Agent, home: Option<&Path>) {
    let Event::Update { changes, .. } = event else {
        return;
    };
    for change in changes {
        if let Change::Commands(commands) = change {
            mark(commands, agent, home);
        }
    }
}

/// Marks the commands that are skills of the user's own. `home` is the user's home folder.
pub fn mark(commands: &mut [SlashCommand], agent: &dyn Agent, home: Option<&Path>) {
    let folders = agent.skill_folders();
    let Some(home) = home.filter(|_| !folders.is_empty()) else {
        return;
    };
    let folders = folders.iter().map(|folder| home.join(folder));
    let names: BTreeSet<String> = folders.flat_map(|folder| names_in(&folder)).collect();
    mark_own_skills(commands, &names);
}

/// The names of the folders in a folder, with those that are links to one. A folder that is not there has none.
fn names_in(folder: &Path) -> Vec<String> {
    let entries = fs::read_dir(folder).into_iter().flatten().flatten();
    entries
        .filter(|entry| entry.path().is_dir())
        .filter_map(|entry| entry.file_name().into_string().ok())
        .collect()
}
