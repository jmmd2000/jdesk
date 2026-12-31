//! Archiving, restoring and deleting a chat.

// The lint allows `unwrap` in tests, but it can't tell that the helper functions here are test code.
#![allow(clippy::unwrap_used)]

#[path = "common/agent.rs"]
mod agent;
#[path = "common/browser.rs"]
mod browser;
mod common;

use agent::{Desk, ends, says};
use serde_json::{Value, json};

fn script() -> Value {
    json!({ "prompts": {
        "Count": [
            says("Twelve."),
            { "write_artefact": { "path": "count.md", "text": "12" } },
            ends(),
        ],
        "Wait": ["wait_for_cancel", ends()],
    }})
}

fn code(reply: &Value) -> &str {
    reply["error"]["data"]["code"].as_str().unwrap_or("none")
}

#[test]
fn an_archived_chat_sleeps_and_takes_no_prompt_until_it_is_restored() {
    let mut desk = Desk::open();
    let id = desk.start_chat(&script(), "Count");
    desk.wait_for_state(&id, "idle");
    let archive = |archived: bool| json!({ "chat_id": id, "archived": archived });
    let prompt = |text: &str| json!({ "chat_id": id, "text": text });

    desk.client.result("chat.archive", archive(true));
    assert!(desk.chat(&id)["archived_at"].is_i64());
    assert_eq!(desk.processes(), Vec::<String>::new());
    let refused = desk.client.ask("chat.prompt", prompt("Count"));
    assert_eq!(code(&refused), "read_only");
    assert_eq!(desk.waiting(&id), Vec::<Value>::new());

    desk.client.result("chat.archive", archive(false));
    assert_eq!(desk.chat(&id)["archived_at"], Value::Null);
    desk.client.result("chat.prompt", prompt("Wait"));
    desk.wait_for_state(&id, "working");
    let refused = desk.client.ask("chat.archive", archive(true));
    assert_eq!(code(&refused), "turn_running");
    desk.close();
}

#[test]
fn a_deleted_chat_is_gone_with_its_files_and_only_once_it_has_no_work() {
    let mut desk = Desk::open();
    let id = desk.start_chat(&script(), "Count");
    desk.wait_until(|desk| {
        let kept = json!({ "chat_id": id });
        let kept = desk.client.result("chat.artefacts", kept);
        kept["rows"].as_array().unwrap().len() == 2
    });
    let other = desk.start_chat(&script(), "Count");
    let this_chat = json!({ "chat_id": id });

    desk.client
        .result("chat.prompt", json!({ "chat_id": id, "text": "Wait" }));
    desk.wait_until(|desk| desk.statuses(&id).last().unwrap() == "running");
    let refused = desk.client.ask("chat.delete", this_chat.clone());
    assert_eq!(code(&refused), "turn_running");
    let turn_id = desk.rows(&id, "turn")[1]["id"].clone();
    desk.client
        .result("chat.cancel", json!({ "chat_id": id, "turn_id": turn_id }));
    desk.wait_for_state(&id, "idle");

    let files = |desk: &Desk, id: &str| {
        let data = desk.helper.data();
        ["trace", "artefacts"].map(|folder| data.join(folder).join(id).exists())
    };
    assert_eq!(files(&desk, &id), [true, true]);
    // The agent is still awake, and is ended first.
    desk.client.result("chat.delete", this_chat.clone());
    assert_eq!(files(&desk, &id), [false, false]);
    assert_eq!(files(&desk, &other), [true, true]);
    for (method, params) in [
        ("chat.history", this_chat.clone()),
        ("chat.delete", this_chat),
        ("chat.prompt", json!({ "chat_id": id, "text": "Count" })),
        ("chat.archive", json!({ "chat_id": id, "archived": true })),
    ] {
        let refused = desk.client.ask(method, params);
        assert_eq!(code(&refused), "unknown_chat", "{method}");
    }

    desk.helper.restart();
    desk.client = desk.helper.connect();
    let chats = desk.listed("chat");
    assert_eq!(chats.len(), 1);
    assert_eq!(chats[0]["id"], other);
    desk.close();
}

#[test]
fn a_title_of_the_users_own_stays_until_it_is_emptied() {
    let mut desk = Desk::open();
    let script = json!({ "prompts": { "Hello": [says("Hello."), ends()] } });
    let id = desk.start_chat(&script, "Hello");
    desk.wait_until(|desk| desk.statuses(&id) == ["ended"]);
    let mut rename = |title: Value| {
        let params = json!({ "chat_id": id, "title": title });
        desk.client.result("chat.rename", params);
        desk.chat(&id)["title_by_user"].clone()
    };
    assert_eq!(rename(json!("  High tides ")), "High tides");
    let long = "a".repeat(300);
    assert_eq!(rename(json!(long)).as_str().unwrap().len(), 200);
    assert_eq!(rename(json!(" ")), Value::Null);
    assert_eq!(rename(json!("Low tides")), "Low tides");
    assert_eq!(rename(Value::Null), Value::Null);
    let unknown = desk
        .client
        .ask("chat.rename", json!({ "chat_id": "none", "title": "a" }));
    assert_eq!(
        unknown["error"]["data"]["code"], "unknown_chat",
        "{unknown}"
    );
    desk.close();
}
