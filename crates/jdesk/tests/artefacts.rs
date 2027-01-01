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
use browser::{HTTPReply, send};
use serde_json::{Map, Value, json};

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

/// Asks for an address, and gives the port it is on and its path.
fn open(desk: &mut Desk, artefact: &Value) -> (u16, String) {
    let params = json!({ "artefact_id": artefact, "position": 1 });
    let address = desk.client.result("artefact.open", params)["address"]
        .as_str()
        .unwrap()
        .to_string();
    let rest = address.strip_prefix("http://127.0.0.1:").unwrap();
    let (port, token) = rest.split_once('/').unwrap();
    assert_eq!(token.len(), 64);
    (port.parse().unwrap(), format!("/{token}"))
}

fn get((port, path): &(u16, String)) -> HTTPReply {
    send(*port, "GET", path, &[], None)
}

fn error_code(reply: &Value) -> &str {
    reply["error"]["data"]["code"].as_str().unwrap_or("none")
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
    let told = "This chat runs in jdesk";
    assert!(desk.trace_has(&id, "to_agent", told), "{told}");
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

#[test]
fn a_page_is_shown_once_and_shut_off_from_everything() {
    let mut desk = Desk::open();
    let (_, artefact) = chat_with(&mut desk, "tide.html", PAGE);
    let address = open(&mut desk, &artefact);
    assert_ne!(address.0, desk.helper.port);
    let shown = get(&address);
    assert_eq!((shown.status, shown.body.as_str()), (200, PAGE));
    let policy = |sandbox: &str, scripts: &str| {
        format!(
            "{sandbox}; default-src 'none'; {scripts}style-src 'unsafe-inline'; img-src data:; font-src data:; media-src data:; base-uri 'none'; form-action 'none'; frame-ancestors {}",
            desk.helper.origin()
        )
    };
    let without_scripts = policy("sandbox", "");
    let with_scripts = policy("sandbox allow-scripts", "script-src 'unsafe-inline'; ");
    for (name, value) in [
        ("content-type", "text/html; charset=utf-8"),
        ("content-security-policy", with_scripts.as_str()),
        ("connection-allowlist", "()"),
        ("x-content-type-options", "nosniff"),
        ("referrer-policy", "no-referrer"),
        ("cache-control", "no-store"),
        ("cross-origin-resource-policy", "same-origin"),
        ("x-dns-prefetch-control", "off"),
        (
            "permissions-policy",
            "camera=(), microphone=(), geolocation=(), display-capture=(), clipboard-read=(), clipboard-write=()",
        ),
    ] {
        assert_eq!(shown.header(name), Some(value), "{name}");
    }
    assert_eq!(get(&address).status, 404);

    // An address keeps the setting of the moment it was made.
    let made_before = open(&mut desk, &artefact);
    let stop = json!({ "artefact_id": artefact, "allowed": false });
    let (_, rows) = desk.client.ask_and_hear("artefact.setScripts", stop);
    assert_eq!(rows[0]["row"]["scripts_allowed"], false);
    let policy_at = |address| {
        get(address)
            .header("content-security-policy")
            .unwrap()
            .to_string()
    };
    assert_eq!(policy_at(&made_before), with_scripts);
    assert_eq!(policy_at(&open(&mut desk, &artefact)), without_scripts);
    desk.close();
}

#[test]
fn answers_are_kept_over_a_new_version_and_only_when_they_are_flat_and_small() {
    let mut desk = Desk::open();
    let (id, artefact) = chat_with(&mut desk, "form.html", PAGE);
    let kept = json!({ "Colour": "blue\n", "Size": 0.425_000_000_000_000_04, "Lid": true, "Extras": ["rope", "tar"] });
    let sent = json!({ "Colour": "red" });
    for (field, answers) in [("answers", &kept), ("sent_answers", &sent)] {
        let params = json!({ "artefact_id": artefact, field: answers });
        desk.client.result("artefact.saveAnswers", params);
    }

    let many: Map<String, Value> = (0..201).map(|n| (n.to_string(), json!(1))).collect();
    for refused in [
        json!({ "a": { "b": 1 } }),
        json!({ "a": [1] }),
        json!({ "a": null }),
        json!(["a"]),
        json!("a"),
        json!({ "a": "é".repeat(4096) }),
        json!(many),
    ] {
        for field in ["answers", "sent_answers"] {
            let params = json!({ "artefact_id": artefact, field: refused });
            let reply = desk.client.ask("artefact.saveAnswers", params);
            assert_eq!(error_code(&reply), "bad_params", "{field}: {refused}");
        }
    }
    let (_, text) = chat_with(&mut desk, "tide.txt", PAGE);
    let params = json!({ "artefact_id": text, "answers": kept });
    let reply = desk.client.ask("artefact.saveAnswers", params);
    assert_eq!(error_code(&reply), "bad_params");

    fs::write(folder(&desk, &id).join("form.html"), "<h1>Second</h1>").unwrap();
    desk.wait_until(|desk| counts(desk, &id) == [("form.html".to_string(), 2)]);
    let reply = desk
        .client
        .result("chat.artefacts", json!({ "chat_id": id }));
    let row = &rows_of(&reply, "artefact")[0];
    assert_eq!((&row["answers"], &row["sent_answers"]), (&kept, &sent));
    desk.close();
}

#[test]
fn the_port_for_pages_answers_nothing_else() {
    let mut desk = Desk::open();
    let (_, artefact) = chat_with(&mut desk, "tide.html", PAGE);
    let address = open(&mut desk, &artefact);
    let (port, path) = &address;
    let localhost = format!("localhost:{port}");
    for host in [localhost.as_str(), "example.com"] {
        assert_eq!(
            send(*port, "GET", path, &[("Host", host)], None).status,
            404
        );
    }
    for method in ["HEAD", "POST", "OPTIONS"] {
        assert_eq!(send(*port, method, path, &[], None).status, 404, "{method}");
    }
    for other in ["/", "/api", "/health", "/../secret.txt", "/index.html"] {
        assert_eq!(send(*port, "GET", other, &[], None).status, 404, "{other}");
    }
    // None of these has used the address up.
    assert_eq!(get(&address).status, 200);

    let policy = desk.helper.get("/", &[]);
    let policy = policy.header("content-security-policy").unwrap();
    assert!(
        policy.contains(&format!("frame-src http://127.0.0.1:{port};")),
        "{policy}"
    );
    assert!(policy.contains("manifest-src 'self'"), "{policy}");
    desk.close();
}

#[test]
fn only_a_page_that_is_there_can_be_opened() {
    let mut desk = Desk::open();
    let (_, page) = chat_with(&mut desk, "tide.html", PAGE);
    let (_, text) = chat_with(&mut desk, "tide.txt", PAGE);
    for (artefact, position, code) in [
        (&page, 2, "unknown_artefact"),
        (&page, 0, "unknown_artefact"),
        (&json!("none"), 1, "unknown_artefact"),
        (&text, 1, "bad_params"),
    ] {
        let params = json!({ "artefact_id": artefact, "position": position });
        assert_eq!(error_code(&desk.client.ask("artefact.open", params)), code);
    }
    let params = json!({ "artefact_id": text, "allowed": true });
    assert_eq!(
        error_code(&desk.client.ask("artefact.setScripts", params)),
        "bad_params"
    );
    desk.close();
}
