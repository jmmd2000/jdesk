//! Which slash commands are the user's own skills.

// The lint allows `unwrap` in tests, but it can't tell that the helper functions here are test code.
#![allow(clippy::unwrap_used)]

#[path = "common/agent.rs"]
mod agent;
#[path = "common/browser.rs"]
mod browser;
mod common;

use std::fs;
use std::os::unix::fs::symlink;
use std::path::Path;

use agent::{Desk, ends, says};
use serde_json::{Value, json};

/// A home folder with one skill in each place that an agent looks in, and one that is a link to a folder elsewhere.
fn make_home(home: &Path) {
    for skill in [
        "elsewhere/fold",
        ".codex/skills/tides",
        ".gemini/skills/lamps",
        ".gemini/config/skills/bells",
        ".gemini/antigravity-cli/skills/ropes",
    ] {
        fs::create_dir_all(home.join(skill)).unwrap();
    }
    fs::create_dir_all(home.join(".agents/skills")).unwrap();
    symlink(
        home.join("elsewhere/fold"),
        home.join(".agents/skills/fold"),
    )
    .unwrap();
    fs::write(home.join(".agents/skills/notes"), "").unwrap();
}

/// The names of the commands that count as the user's own.
fn own(commands: &Value) -> Vec<&str> {
    let commands = commands.as_array().unwrap().iter();
    let own = commands.filter(|command| command["source"] == "user");
    own.map(|command| command["name"].as_str().unwrap())
        .collect()
}

#[test]
fn a_command_named_as_a_folder_of_skills_is_the_users_own() {
    let home = tempfile::tempdir().unwrap();
    make_home(home.path());
    let mut desk = Desk::open_with(vec![("HOME", home.path().display().to_string())]);
    let names = [
        "fold", "tides", "lamps", "bells", "ropes", "notes", "review",
    ];
    for (place, (agent, mark, expected)) in [
        ("claude", "", vec![]),
        ("codex", "$", vec!["$fold", "$tides"]),
        ("antigravity", "", vec!["fold", "lamps", "bells", "ropes"]),
    ]
    .into_iter()
    .enumerate()
    {
        let commands: Vec<Value> = names
            .iter()
            .map(|name| json!({ "name": format!("{mark}{name}"), "description": "" }))
            .collect();
        let script =
            json!({ "commands": commands, "prompts": { "Hello": [says("Hello."), ends()] } });
        let id = desk.start_chat_with(agent, &script, "Hello");
        desk.wait_until(|desk| desk.statuses(&id) == ["ended"]);
        let segment = desk.rows(&id, "segment").remove(0);
        assert_eq!(own(&segment["commands"]), expected, "{agent}");
        let agents = desk.client.result("agents.list", json!({}));
        assert_eq!(own(&agents["agents"][place]["commands"]), expected);
    }

    // A new skill counts from the next list on, and for a chat from its next session on.
    fs::create_dir(home.path().join(".codex/skills/review")).unwrap();
    let agents = desk.client.result("agents.list", json!({}));
    let codex = own(&agents["agents"][1]["commands"]);
    assert_eq!(codex, ["$fold", "$tides", "$review"]);
    desk.close();
}

#[test]
fn a_chat_that_sleeps_shows_a_new_skill_after_a_restart() {
    let home = tempfile::tempdir().unwrap();
    make_home(home.path());
    let mut desk = Desk::open_with(vec![("HOME", home.path().display().to_string())]);
    let commands = json!([{ "name": "$review", "description": "" }]);
    let script = json!({ "commands": commands, "prompts": { "Hello": [says("Hello."), ends()] } });
    let id = desk.start_chat_with("codex", &script, "Hello");
    desk.wait_until(|desk| desk.statuses(&id) == ["ended"]);
    assert!(own(&desk.rows(&id, "segment")[0]["commands"]).is_empty());

    fs::create_dir(home.path().join(".codex/skills/review")).unwrap();
    desk.helper.restart();
    desk.client = desk.helper.connect();
    assert_eq!(own(&desk.rows(&id, "segment")[0]["commands"]), ["$review"]);
    desk.close();
}
