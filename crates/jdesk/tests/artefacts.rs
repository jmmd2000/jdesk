//! Files that an agent makes for the user to look at: their versions, and the port that shows a page.

// The lint allows `unwrap` in tests, but it can't tell that the helper functions here are test code.
#![allow(clippy::unwrap_used)]

#[path = "common/agent.rs"]
mod agent;
#[path = "common/browser.rs"]
mod browser;
mod common;

use std::fs;
use std::os::unix::fs::symlink;
use std::path::PathBuf;

use agent::{Desk, ends, rows_of};
use serde_json::{Value, json};

const PAGE: &str = "<h1>Tides</h1><script>go()</script>";

fn writes(path: &str, text: &str) -> Value {
    json!({ "write_artefact": { "path": path, "text": text } })
}

fn folder(desk: &Desk, chat_id: &str) -> PathBuf {
    desk.helper.data().join("artefacts").join(chat_id)
}

/// The versions of each artefact of the chat, by path.
fn versions(desk: &mut Desk, chat_id: &str) -> Vec<(String, Vec<Value>)> {
    let params = json!({ "chat_id": chat_id });
    let reply = desk.client.result("chat.artefacts", params);
    let versions = rows_of(&reply, "artefact_version");
    let mut found: Vec<(String, Vec<Value>)> = rows_of(&reply, "artefact")
        .iter()
        .map(|artefact| {
            let own = versions
                .iter()
                .filter(|version| version["artefact_id"] == artefact["id"]);
            let path = artefact["path"].as_str().unwrap().to_string();
            (path, own.cloned().collect())
        })
        .collect();
    found.sort_by(|one, other| one.0.cmp(&other.0));
    found
}

fn counts(desk: &mut Desk, chat_id: &str) -> Vec<(String, usize)> {
    let versions = versions(desk, chat_id).into_iter();
    versions.map(|(path, own)| (path, own.len())).collect()
}

/// Starts a chat that writes one file, and gives the chat's ID and the artefact's once the file is there.
fn chat_with(desk: &mut Desk, path: &str, text: &str) -> (String, Value) {
    let script = json!({ "prompts": { "Draw": [writes(path, text), ends()] } });
    let id = desk.start_chat(&script, "Draw");
    desk.wait_until(|desk| counts(desk, &id).len() == 1);
    let params = json!({ "chat_id": id });
    let reply = desk.client.result("chat.artefacts", params);
    let artefact = rows_of(&reply, "artefact")[0]["id"].clone();
    (id, artefact)
}

#[test]
fn each_content_of_a_file_is_a_version_with_the_turn_that_made_it() {
    let mut desk = Desk::open();
    let script = json!({ "prompts": {
        "Draw": [writes("charts/tide.md", "# One"), { "wait": 1500 }, writes("charts/tide.md", "# Two"), { "wait": 1500 }, ends()],
        "Again": [writes("charts/tide.md", "# Two"), writes("tide.html", PAGE), { "wait": 1500 }, ends()],
    }});
    let id = desk.start_chat(&script, "Draw");
    desk.wait_until(|desk| desk.statuses(&id) == ["ended"]);
    desk.wait_until(|desk| counts(desk, &id) == [("charts/tide.md".to_string(), 2)]);
    let turn = desk.rows(&id, "turn")[0]["id"].clone();
    let sign_in = desk.helper.sign_in();
    let (_, tide) = versions(&mut desk, &id).remove(0);
    for (index, text) in ["# One", "# Two"].iter().enumerate() {
        let version = &tide[index];
        assert_eq!(version["position"], index + 1);
        assert_eq!(version["turn_id"], turn);
        assert_eq!(version["size"], text.len());
        let path = format!("/content/{}", version["content_hash"].as_str().unwrap());
        let file = desk.helper.get(&path, &[("Cookie", &sign_in.cookie)]);
        assert_eq!(file.body, *text);
    }

    // A file that is written again with the same content is no new version.
    let params = json!({ "chat_id": id, "text": "Again" });
    desk.client.result("chat.prompt", params);
    desk.wait_until(|desk| desk.statuses(&id) == ["ended", "ended"]);
    let expected = [
        ("charts/tide.md".to_string(), 2),
        ("tide.html".to_string(), 1),
    ];
    desk.wait_until(|desk| counts(desk, &id) == expected);

    let list = desk
        .client
        .result("artefacts.list", json!({ "after": null, "limit": 1 }));
    assert_eq!(rows_of(&list, "artefact")[0]["kind"], "html");
    let rest = desk.client.result(
        "artefacts.list",
        json!({ "after": list["next"], "limit": 1 }),
    );
    assert_eq!(rows_of(&rest, "artefact")[0]["kind"], "markdown");
    assert_eq!(rows_of(&rest, "artefact_version").len(), 2);
    assert_eq!(rest["next"], Value::Null);

    let sent = format!("\"additionalDirectories\":[{}]", json!(folder(&desk, &id)));
    assert!(desk.trace_has(&id, "to_agent", &sent), "{sent}");
    desk.close();
}

#[test]
fn a_link_out_of_the_folder_is_no_artefact_and_a_hostile_name_is_kept_as_it_is() {
    let mut desk = Desk::open();
    let hostile = "<img src=x onerror=alert(1)>\"\n.html";
    let (id, _) = chat_with(&mut desk, hostile, PAGE);
    let secret = desk.helper.parent.path().join("secret.txt");
    symlink(secret, folder(&desk, &id).join("link.txt")).unwrap();
    symlink("..", folder(&desk, &id).join("up")).unwrap();
    fs::write(folder(&desk, &id).join("last.txt"), "last").unwrap();
    let expected = [(hostile.to_string(), 1), ("last.txt".to_string(), 1)];
    desk.wait_until(|desk| counts(desk, &id) == expected);
    desk.close();
}

#[test]
fn a_file_that_changed_while_no_helper_ran_is_found_at_the_next_start() {
    let mut desk = Desk::open();
    let (id, _) = chat_with(&mut desk, "notes.txt", "one");
    desk.helper.stop();
    fs::write(folder(&desk, &id).join("notes.txt"), "two").unwrap();
    desk.helper.run();
    desk.client = desk.helper.connect();
    desk.wait_until(|desk| counts(desk, &id) == [("notes.txt".to_string(), 2)]);
    // Nobody was working then.
    assert_eq!(versions(&mut desk, &id)[0].1[1]["turn_id"], Value::Null);
    desk.close();
}
