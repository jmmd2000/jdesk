//! Chats that were started outside jdesk. Every session here is made up.

// The lint allows `unwrap` in tests, but it can't tell that the helper functions here are test code.
#![allow(clippy::unwrap_used)]

#[path = "common/agent.rs"]
mod agent;
#[path = "common/browser.rs"]
mod browser;
mod common;

use std::fs;
use std::path::Path;
use std::thread;
use std::time::Duration;

use agent::{Desk, ends, rows_of, says};
use serde_json::{Value, json};

fn chunk(kind: &str, id: &str, text: &str) -> Value {
    json!({ "sessionUpdate": kind, "messageId": id, "content": { "type": "text", "text": text } })
}

fn asks(id: &str, text: &str) -> Value {
    chunk("user_message_chunk", id, text)
}

fn answers(id: &str, text: &str) -> Value {
    chunk("agent_message_chunk", id, text)
}

/// A session of one question and its answer, last changed at this minute of a day.
fn session(agent: &str, id: &str, folder: &Path, minute: u32) -> Value {
    json!({
        "id": id,
        "agent": agent,
        "folder": folder,
        "title": format!("Title of {id}"),
        "updated_at": format!("2026-12-30T10:{minute:02}:00Z"),
        "updates": [asks("1", "How deep is it?"), answers("2", &format!("{id} is two metres deep."))],
    })
}

/// The home folder of the fake agents, and a working folder of the sessions.
struct Home {
    parent: tempfile::TempDir,
}

impl Home {
    fn new() -> Home {
        let parent = tempfile::tempdir().unwrap();
        fs::create_dir(parent.path().join("pond")).unwrap();
        Home { parent }
    }

    fn folder(&self) -> std::path::PathBuf {
        self.parent.path().join("pond")
    }

    /// Claude and Codex give a history without opening the session, and Antigravity does not.
    fn write(&self, sessions: &[Value]) {
        let script = json!({
            "reads_sessions": ["claude", "codex"],
            "sessions": sessions,
            "prompts": { "And the other end?": [says("One metre."), ends()] },
        });
        // The agents read it at any time, so it is never half written.
        let new = self.parent.path().join("new.json");
        fs::write(&new, script.to_string()).unwrap();
        fs::rename(new, self.parent.path().join("fake-agent.json")).unwrap();
    }

    fn open(&self) -> Desk {
        self.open_with_limit("3")
    }

    fn open_with_limit(&self, limit: &str) -> Desk {
        Desk::open_with(vec![
            ("FAKE_AGENT_HOME", self.parent.path().display().to_string()),
            ("JDESK_LIVE_LIMIT", limit.to_string()),
        ])
    }
}

fn code(reply: &Value) -> &str {
    reply["error"]["data"]["code"].as_str().unwrap_or("none")
}

fn refresh(desk: &mut Desk) {
    let reply = desk.client.result("outside.refresh", json!({}));
    assert_eq!(reply, json!({ "failed": [] }));
}

/// The row of the session with this title.
fn listed(desk: &mut Desk, id: &str) -> Option<Value> {
    let title = format!("Title of {id}");
    let sessions = desk.listed("outside_session");
    sessions.into_iter().find(|row| row["title"] == title)
}

/// The ID of the session's chat, once it has one.
fn wait_for_chat_of(desk: &mut Desk, id: &str) -> String {
    desk.wait_until(|desk| listed(desk, id).is_some_and(|row| row["chat_id"].is_string()));
    let session = listed(desk, id).unwrap();
    session["chat_id"].as_str().unwrap().to_string()
}

fn sources(desk: &mut Desk, id: &str) -> Vec<Value> {
    let segments = desk.database();
    let mut statement = segments
        .prepare(
            "SELECT source, hidden, read_short FROM segment WHERE chat_id = ?1 ORDER BY position",
        )
        .unwrap();
    let rows = statement.query_map([id], |row| {
        let (source, hidden, short): (String, bool, bool) = (row.get(0)?, row.get(1)?, row.get(2)?);
        Ok(json!([source, hidden, short]))
    });
    rows.unwrap().map(Result::unwrap).collect()
}

#[test]
fn a_client_that_opens_the_list_gets_every_session_and_the_readable_ones_become_chats() {
    let home = Home::new();
    let own = home.parent.path().join("jdesk_dev/empty/plan-antigravity");
    let mut part = session("codex", "Weir", &home.folder(), 2);
    part["updates"] = json!([answers("2", "The weir is closed.")]);
    home.write(&[
        session("claude", "Pond", &home.folder(), 3),
        part,
        session("antigravity", "Lake", &home.folder(), 1),
        session("antigravity", "Own", &own, 5),
    ]);
    let mut desk = home.open();
    let made = desk.client.result(
        "chat.start",
        json!({ "folder": home.folder(), "agent": "claude", "text": "And the other end?" }),
    );

    let pond = wait_for_chat_of(&mut desk, "Pond");
    let weir = wait_for_chat_of(&mut desk, "Weir");
    assert_eq!(
        desk.messages(&pond),
        ["user: How deep is it?", "agent: Pond is two metres deep."]
    );
    assert_eq!(desk.statuses(&pond), ["ended"]);
    let chat = desk.chat(&pond);
    assert_eq!(
        json!([chat["origin"], chat["source"], chat["agent"], chat["title"]]),
        json!(["outside", "read", "claude", "Title of Pond"])
    );
    assert_eq!(chat["last_activity_at"], 1_798_624_980_000_i64);
    assert_eq!(sources(&mut desk, &pond), [json!(["read", false, false])]);
    assert_eq!(sources(&mut desk, &weir), [json!(["read", false, true])]);
    // The order is by time, though the older one may have been read last.
    let order: Vec<Value> = desk
        .listed("chat")
        .into_iter()
        .map(|chat| chat["id"].clone())
        .collect();
    assert_eq!(order, [made["chat_id"].clone(), json!(pond), json!(weir)]);

    let lake = listed(&mut desk, "Lake").unwrap();
    assert_eq!(lake["chat_id"], Value::Null);
    assert_eq!(listed(&mut desk, "Own"), None);
    let found = desk
        .client
        .result("search.find", json!({ "text": "pond two metres" }));
    assert_eq!(found["results"][0]["chat_id"], json!(pond));
    // The agent's process goes once it has nothing to do.
    desk.wait_until(|desk| desk.processes().iter().all(|one| !one.contains("codex")));
    desk.close();
}

#[test]
fn a_chat_on_screen_grows_with_its_session_and_an_unwatched_one_does_not() {
    let home = Home::new();
    let mut pond = session("claude", "Pond", &home.folder(), 3);
    home.write(std::slice::from_ref(&pond));
    let mut desk = home.open();
    refresh(&mut desk);
    let id = wait_for_chat_of(&mut desk, "Pond");
    let follow = |desk: &mut Desk, id: Value| {
        let reply = desk
            .client
            .result("outside.follow", json!({ "chat_id": id }));
        assert_eq!(reply, json!({}));
    };
    follow(&mut desk, json!(id));

    let call = json!({ "sessionUpdate": "tool_call", "toolCallId": "m", "title": "Measure", "status": "in_progress" });
    let updates = pond["updates"].as_array_mut().unwrap();
    updates.extend([asks("3", "Measure it again."), call]);
    home.write(std::slice::from_ref(&pond));
    desk.wait_until(|desk| desk.rows(&id, "tool_call").len() == 1);
    let done =
        json!({ "sessionUpdate": "tool_call_update", "toolCallId": "m", "status": "completed" });
    let updates = pond["updates"].as_array_mut().unwrap();
    updates.extend([done, answers("4", "Still two metres.")]);
    home.write(std::slice::from_ref(&pond));
    // The row goes out before its text.
    let last = "agent: Still two metres.";
    desk.wait_until(|desk| desk.messages(&id).last().is_some_and(|text| text == last));

    let calls = desk.rows(&id, "tool_call");
    assert_eq!(calls.len(), 1);
    assert_eq!(calls[0]["status"], "completed");
    assert_eq!(desk.statuses(&id), ["ended", "ended"]);
    assert_eq!(desk.messages(&id).len(), 4);

    follow(&mut desk, Value::Null);
    let updates = pond["updates"].as_array_mut().unwrap();
    updates.push(asks("5", "And now?"));
    home.write(std::slice::from_ref(&pond));
    thread::sleep(Duration::from_millis(2_600));
    assert_eq!(desk.messages(&id).len(), 4);
    // The list says that the session has changed, so its chat is brought up to date without being on screen.
    pond["updated_at"] = json!("2026-12-30T11:00:00Z");
    home.write(&[pond]);
    refresh(&mut desk);
    desk.wait_until(|desk| desk.messages(&id).len() == 5);
    assert_eq!(sources(&mut desk, &id), [json!(["read", false, false])]);
    desk.close();
}

#[test]
fn a_session_whose_place_the_agent_has_lost_is_read_again_from_the_start() {
    let home = Home::new();
    let mut pond = session("codex", "Pond", &home.folder(), 3);
    home.write(std::slice::from_ref(&pond));
    let mut desk = home.open();
    refresh(&mut desk);
    let id = wait_for_chat_of(&mut desk, "Pond");

    pond["forgets_cursors"] = json!(true);
    pond["updated_at"] = json!("2026-12-30T11:00:00Z");
    let updates = pond["updates"].as_array_mut().unwrap();
    updates.push(asks("3", "And now?"));
    home.write(&[pond]);
    refresh(&mut desk);
    desk.wait_until(|desk| sources(desk, &id).len() == 2);
    assert_eq!(
        sources(&mut desk, &id),
        [json!(["read", true, false]), json!(["read", false, false])]
    );
    desk.close();
}

#[test]
fn a_session_that_has_to_be_loaded_is_brought_in_again_when_it_has_changed() {
    let home = Home::new();
    let mut lake = session("antigravity", "Lake", &home.folder(), 1);
    home.write(std::slice::from_ref(&lake));
    let mut desk = home.open();
    refresh(&mut desk);
    let row = listed(&mut desk, "Lake").unwrap();
    let read = json!({ "id": row["id"] });

    let chat = desk.client.result("outside.read", read.clone());
    let id = chat["chat_id"].as_str().unwrap().to_string();
    let row = listed(&mut desk, "Lake").unwrap();
    assert_eq!(row["chat_id"], json!(id));
    assert_eq!(row["updated_after_load"], row["updated_at"]);

    lake["updated_at"] = json!("2026-12-30T12:00:00Z");
    let updates = lake["updates"].as_array_mut().unwrap();
    updates.push(asks("3", "And the shore?"));
    home.write(std::slice::from_ref(&lake));
    refresh(&mut desk);
    let row = listed(&mut desk, "Lake").unwrap();
    assert!(row["updated_at"].as_i64() > row["updated_after_load"].as_i64());
    assert_eq!(desk.client.result("outside.read", read.clone()), chat);
    assert_eq!(
        sources(&mut desk, &id),
        [json!(["load", true, false]), json!(["load", false, false])]
    );
    assert_eq!(desk.chat(&id)["generation"], 1);

    lake["is_gone"] = json!(true);
    home.write(&[lake]);
    assert_eq!(code(&desk.client.ask("outside.read", read)), "session_gone");
    let missing = json!({ "id": "none" });
    let refused = desk.client.ask("outside.read", missing);
    assert_eq!(code(&refused), "session_gone");
    desk.close();
}

#[test]
fn a_chat_goes_on_in_a_copy_that_jdesk_runs() {
    let home = Home::new();
    let mut pond = session("claude", "Pond", &home.folder(), 3);
    home.write(std::slice::from_ref(&pond));
    let mut desk = home.open_with_limit("1");
    refresh(&mut desk);
    let id = wait_for_chat_of(&mut desk, "Pond");
    let prompt = json!({ "chat_id": id, "text": "And the other end?" });
    let refused = desk.client.ask("chat.prompt", prompt.clone());
    assert_eq!(code(&refused), "read_only");

    // What the other program wrote last comes along.
    let updates = pond["updates"].as_array_mut().unwrap();
    updates.push(answers("3", "It is murky."));
    home.write(std::slice::from_ref(&pond));
    let fork = json!({ "chat_id": id });
    desk.client.result("outside.fork", fork.clone());
    assert_eq!(desk.chat(&id)["source"], "live");
    assert_eq!(code(&desk.client.ask("outside.fork", fork)), "bad_params");

    desk.client.result("chat.prompt", prompt);
    desk.wait_until(|desk| {
        desk.messages(&id)
            .last()
            .is_some_and(|last| last.contains("One"))
    });
    assert_eq!(
        desk.messages(&id),
        [
            "user: How deep is it?",
            "agent: Pond is two metres deep.",
            "agent: It is murky.",
            "user: And the other end?",
            "agent: One metre.",
        ]
    );
    assert!(desk.trace_has(&id, "to_agent", "\"session/fork\""));
    let session_id: String = desk
        .database()
        .query_row(
            "SELECT session_id FROM segment WHERE chat_id = ?1 AND source = 'live'",
            [&id],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(session_id, "copy-of-Pond");

    // The copy is one of jdesk's own now. The session it came from no longer changes the chat.
    let updates = pond["updates"].as_array_mut().unwrap();
    updates.push(asks("9", "Something else"));
    pond["updated_at"] = json!("2026-12-30T12:00:00Z");
    let copy = session("claude", "copy-of-Pond", &home.folder(), 9);
    home.write(&[pond, copy]);
    refresh(&mut desk);
    assert_eq!(listed(&mut desk, "copy-of-Pond"), None);
    assert_eq!(desk.messages(&id).len(), 5);
    desk.close();
}

#[test]
fn a_deleted_chat_stays_away_and_so_does_a_session_that_its_agent_has_no_more() {
    let home = Home::new();
    let pond = session("claude", "Pond", &home.folder(), 3);
    let lake = session("antigravity", "Lake", &home.folder(), 1);
    home.write(&[pond.clone(), lake]);
    let mut desk = home.open();
    refresh(&mut desk);
    let id = wait_for_chat_of(&mut desk, "Pond");
    assert!(listed(&mut desk, "Lake").is_some());

    desk.client.result("chat.delete", json!({ "chat_id": id }));
    home.write(&[pond]);
    refresh(&mut desk);
    let list = desk.client.result("chats.list", json!({}));
    assert_eq!(rows_of(&list, "outside_session"), Vec::<Value>::new());
    assert_eq!(rows_of(&list, "chat"), Vec::<Value>::new());
    desk.close();
}
