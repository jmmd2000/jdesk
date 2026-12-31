//! Reads what the user has set up in each agent, for the set-up check. It changes nothing.
//!
//! No text of a file goes into the result or the log. The files with an agent's sign-in are never opened.

use std::collections::BTreeSet;
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use jdesk_core::agent::Agent;
use jdesk_core::api::{AgentSetup, Instructions, InstructionsState, ServerSource, SetupServer};
use jdesk_core::mcp_server::{StoredServer, lacking};
use jdesk_core::own_server::OwnServer;
use jdesk_core::setup::{
    GuardFiles, PushGuard, SetupFiles, imported_file, is_same_text, looks_for_push,
};

use crate::log::Log;

/// A larger file is not read. Claude keeps more than its servers in the same file, so that one can be a few MB.
const LARGEST_FILE: u64 = 64 * 1024 * 1024;
/// How deep a file of instructions can pull in others.
const DEEPEST_IMPORT: usize = 5;
const SKILL_FILE: &str = "SKILL.md";

/// `handed` has the MCP servers that jdesk hands to an agent that lacks them. It waits for the disk, so call it on a blocking thread.
pub fn read(
    agents: Vec<Arc<dyn Agent>>,
    handed: &[StoredServer],
    home: &Path,
    log: &Log,
) -> Vec<AgentSetup> {
    // The text that the others are compared with.
    let mut first: Option<InstructionsText> = None;
    let mut setups = Vec::new();
    for agent in agents {
        let Some(files) = agent.setup_files() else {
            continue;
        };
        setups.push(AgentSetup {
            agent: agent.kind(),
            instructions: instructions(&files, home, &mut first),
            skills: skills(&files, home),
            servers: servers(agent.as_ref(), handed, home, log),
            has_push_guard: has_push_guard(&files.guard, home),
        });
    }
    setups
}

// Instructions

struct InstructionsText {
    as_written: String,
    /// With the text of each file that it pulls in. Only Claude does that, so the others may have it written out.
    whole: String,
}

fn instructions(
    files: &SetupFiles,
    home: &Path,
    first: &mut Option<InstructionsText>,
) -> Instructions {
    let found = files.instructions.iter().find_map(|path| {
        let file = home.join(path);
        let text = read_text(&file)?;
        Some((path, file, text))
    });
    let Some((path, file, text)) = found else {
        let usual = files.instructions.first().copied().unwrap_or_default();
        return Instructions {
            path: format!("~/{usual}"),
            state: InstructionsState::Missing,
        };
    };
    let mut state = InstructionsState::Ok;
    if let Some(first) = first {
        let is_same = is_same_text(&text, &first.as_written) || is_same_text(&text, &first.whole);
        if !is_same {
            state = InstructionsState::Differs;
        }
    } else {
        *first = Some(InstructionsText {
            whole: with_imports(&text, &file, home, DEEPEST_IMPORT),
            as_written: text,
        });
    }
    Instructions {
        path: format!("~/{path}"),
        state,
    }
}

/// The text with each file that it pulls in written out in its place.
fn with_imports(text: &str, file: &Path, home: &Path, depth: usize) -> String {
    // A link counts as the file that it leads to, because the paths in it start there.
    let file = file.canonicalize().unwrap_or_else(|_| file.to_path_buf());
    let folder = file.parent().unwrap_or(home);
    let mut whole = String::new();
    for line in text.lines() {
        let imported = imported_file(line).filter(|_| depth > 0).and_then(|path| {
            let path = in_home(path, home).unwrap_or_else(|| folder.join(path));
            let text = read_text(&path)?;
            Some(with_imports(&text, &path, home, depth - 1))
        });
        whole.push_str(imported.as_deref().unwrap_or(line));
        whole.push('\n');
    }
    whole
}

/// The path of a file that is named from the home folder.
fn in_home(path: &str, home: &Path) -> Option<PathBuf> {
    ["~/", "$HOME/", "${HOME}/"]
        .into_iter()
        .find_map(|start| path.strip_prefix(start))
        .map(|rest| home.join(rest))
}

// Skills

fn skills(files: &SetupFiles, home: &Path) -> Vec<String> {
    let mut names = BTreeSet::new();
    for folder in files.skills {
        let Ok(entries) = fs::read_dir(home.join(folder)) else {
            continue;
        };
        for entry in entries.flatten() {
            let is_skill = entry.path().join(SKILL_FILE).is_file();
            if let (true, Ok(name)) = (is_skill, entry.file_name().into_string()) {
                names.insert(name);
            }
        }
    }
    names.into_iter().collect()
}

// Servers

/// The servers that the agent has by itself, then those that it gets from jdesk.
fn servers(agent: &dyn Agent, handed: &[StoredServer], home: &Path, log: &Log) -> Vec<SetupServer> {
    let own = own_servers(agent, home, log);
    let handed_over = lacking(handed, &own).into_iter().map(|server| SetupServer {
        name: server.for_client().name,
        from: ServerSource::Jdesk,
        has_token: !server.secrets().is_empty(),
    });
    let own = own.iter().map(|server| SetupServer {
        name: server.name.clone(),
        from: ServerSource::Agent,
        has_token: false,
    });
    own.chain(handed_over).collect()
}

fn own_servers(agent: &dyn Agent, home: &Path, log: &Log) -> Vec<OwnServer> {
    let path = agent.server_files().in_home;
    let Some(text) = read_text(&home.join(path)) else {
        return Vec::new();
    };
    let own = agent.own_servers(&text, &[]);
    own.unwrap_or_else(|| {
        log.warn(&format!("could not read the MCP servers in ~/{path}"));
        Vec::new()
    })
}

// The push guard

fn has_push_guard(files: &GuardFiles, home: &Path) -> bool {
    let path = home.join(files.path);
    let candidates = match fs::read_dir(&path) {
        Ok(entries) => entries
            .flatten()
            .map(|entry| entry.path())
            .filter(|file| file.to_string_lossy().ends_with(files.ending))
            .collect(),
        // It is a file, or there is nothing.
        Err(_) => vec![path],
    };
    let texts = candidates.iter().filter_map(|file| read_text(file));
    texts.into_iter().any(|text| match (files.read)(&text) {
        PushGuard::There => true,
        PushGuard::Missing => false,
        PushGuard::InScript(commands) => commands
            .iter()
            .any(|command| looks_for_push(&command_text(command, home))),
    })
}

/// What a command does: its own words, with the text of each script in the place of its path. A script that is not there
/// does nothing.
fn command_text(command: &str, home: &Path) -> String {
    let words = command.split_whitespace().map(|word| {
        let word = word.trim_matches(['"', '\'']);
        let is_full = word.starts_with('/');
        let script = in_home(word, home).or_else(|| is_full.then(|| PathBuf::from(word)));
        match script {
            Some(script) => read_text(&script).unwrap_or_default(),
            None => word.to_string(),
        }
    });
    words.collect::<Vec<String>>().join("\n")
}

/// `None` for a file that is not there or can't be read as text.
fn read_text(file: &Path) -> Option<String> {
    let metadata = fs::metadata(file).ok()?;
    // Opening a pipe would wait for ever.
    if !metadata.is_file() || metadata.len() > LARGEST_FILE {
        return None;
    }
    let mut text = String::new();
    let opened = fs::File::open(file).ok()?;
    opened.take(LARGEST_FILE).read_to_string(&mut text).ok()?;
    Some(text)
}
