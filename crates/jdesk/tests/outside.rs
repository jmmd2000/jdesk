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
use std::process::{Child, Command};
use std::thread;
use std::time::Duration;

use agent::{Desk, ends, rows_of, says, with_program};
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
        let parent = tempfile::Builder::new().suffix("_test").tempdir().unwrap();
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
            "messages": "taken",
            "sessions": sessions,
            "prompts": {
                "And the other end?": [says("One metre."), ends()],
                "And the middle?": [{ "update": answers("middle", "Three metres.") }, ends()],
                "And the banks?": [{ "update": answers("banks", "Steep ones.") }, ends()],
                "/depth": [says("Two "), says("metres.")
                    , ends()],
                "What is on it?": [{ "update": chunk("agent_thought_chunk", "looked", "A picture.") }, says("A heron."), ends()],
                "Drain it.": ["wait_for_cancel", { "end": { "stopReason": "cancelled" } }],
                "Fill it.": [says("With "), "wait_for_cancel", { "end": { "stopReason": "cancelled" } }],
                "Slowly now.": [{ "update": answers("slow", "Very well.") }, { "wait": 1500 }, ends()],
            },
        });
        // The agents read it at any time, so it is never half written.
        let new = self.parent.path().join("new.json");
        fs::write(&new, script.to_string()).unwrap();
        fs::rename(new, self.parent.path().join("fake-agent.json")).unwrap();
    }

    /// What the session holds now, as `write` or an agent left it.
    fn session(&self, id: &str) -> Value {
        let text = fs::read_to_string(self.parent.path().join("fake-agent.json")).unwrap();
        let script: Value = serde_json::from_str(&text).unwrap();
        let sessions = script["sessions"].as_array().unwrap();
        let found = sessions.iter().find(|session| session["id"] == id);
        found.unwrap().clone()
    }

    /// Another program adds a turn to the session.
    fn add_turn(&self, id: &str, number: &str, text: &str) {
        let mut session = self.session(id);
        let updates = session["updates"].as_array_mut().unwrap();
        updates.push(asks(&format!("asked-{number}"), text));
        updates.push(answers(&format!("said-{number}"), "Noted."));
        session["updated_at"] = json!(format!("2026-12-30T12:{number}:00Z"));
        self.write(&[session]);
    }

    /// The texts of the session, in order, without what jdesk told the agent of itself.
    fn texts(&self, id: &str) -> Vec<String> {
        let mut texts = self.all_texts(id);
        texts.retain(|text| !is_introduction(text));
        texts
    }

    fn times_told(&self, id: &str) -> usize {
        let texts = self.all_texts(id);
        texts.iter().filter(|text| is_introduction(text)).count()
    }

    fn all_texts(&self, id: &str) -> Vec<String> {
        let session = self.session(id);
        let updates = session["updates"].as_array().unwrap().iter();
        let text = |update: &Value| update["content"]["text"].as_str().map(str::to_string);
        updates.filter_map(text).collect()
    }

    /// The Claude sessions that another program has open. The first process of the system is never one of jdesk's.
    fn set_open(&self, ids: &[&str]) {
        let open: Vec<Value> = ids
            .iter()
            .map(|id| json!({ "pid": 1, "sessionId": id }))
            .collect();
        fs::write(
            self.parent.path().join("open.json"),
            json!(open).to_string(),
        )
        .unwrap();
    }

    fn times_resumed(&self) -> usize {
        let opened =
            fs::read_to_string(self.parent.path().join("sessions.txt")).unwrap_or_default();
        opened.matches("session/resume").count()
    }

    fn open(&self) -> Desk {
        self.open_with_limit("3")
    }

    /// A helper that reads no session before it is opened.
    fn open_with_limit(&self, limit: &str) -> Desk {
        let mut desk = self.open_reading(limit);
        read_older(&mut desk, false);
        desk
    }

    fn times_read(&self, id: &str) -> usize {
        let read = fs::read_to_string(self.parent.path().join("reads.txt")).unwrap_or_default();
        read.lines().filter(|line| *line == id).count()
    }

    fn open_reading(&self, limit: &str) -> Desk {
        self.set_open(&[]);
        let list = format!("cat '{}/open.json'", self.parent.path().display());
        let mut settings = with_program(self.parent.path(), "claude", &list);
        settings.extend([
            ("FAKE_AGENT_HOME", self.parent.path().display().to_string()),
            (
                "CLAUDE_CONFIG_DIR",
                self.parent
                    .path()
                    .join("claude-config")
                    .display()
                    .to_string(),
            ),
            ("JDESK_LIVE_LIMIT", limit.to_string()),
        ]);
        Desk::open_with(settings)
    }
}

fn is_introduction(text: &str) -> bool {
    text.starts_with("<system-reminder>")
}

fn read_older(desk: &mut Desk, is_on: bool) {
    let mut reply = desk.client.result("settings.get", json!({}));
    reply["settings"]["read_older_chats"] = json!(is_on);
    let settings = json!({ "settings": reply["settings"] });
    desk.client.result("settings.set", settings);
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

/// Brings the session in, as a client does that opens it. Gives the ID of its chat.
fn open_chat_of(desk: &mut Desk, id: &str) -> String {
    desk.wait_until(|desk| listed(desk, id).is_some());
    let session = listed(desk, id).unwrap();
    let reply = desk
        .client
        .result("outside.read", json!({ "id": session["id"] }));
    reply["chat_id"].as_str().unwrap().to_string()
}

fn follow(desk: &mut Desk, id: Value) {
    let reply = desk
        .client
        .result("outside.follow", json!({ "chat_id": id }));
    assert_eq!(reply, json!({}));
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
fn a_listed_session_becomes_a_chat_when_it_is_opened() {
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

    desk.wait_until(|desk| listed(desk, "Lake").is_some());
    for id in ["Pond", "Weir", "Lake"] {
        assert_eq!(listed(&mut desk, id).unwrap()["chat_id"], Value::Null);
    }
    let pond = open_chat_of(&mut desk, "Pond");
    let weir = open_chat_of(&mut desk, "Weir");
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
    let id = open_chat_of(&mut desk, "Pond");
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
    follow(&mut desk, json!(id));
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
    let id = open_chat_of(&mut desk, "Pond");

    pond["forgets_cursors"] = json!(true);
    pond["updated_at"] = json!("2026-12-30T11:00:00Z");
    let updates = pond["updates"].as_array_mut().unwrap();
    updates.push(asks("3", "And now?"));
    home.write(&[pond]);
    refresh(&mut desk);
    follow(&mut desk, json!(id));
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
fn what_is_added_to_a_session_just_after_it_was_loaded_is_brought_in_too() {
    let home = Home::new();
    let mut lake = session("antigravity", "Lake", &home.folder(), 1);
    lake["later"] = json!({
        "updated_at": "2100-01-01T12:00:00Z",
        "updates": [asks("3", "And the shore?")],
    });
    home.write(&[lake]);
    let mut desk = home.open();
    refresh(&mut desk);
    let id = open_chat_of(&mut desk, "Lake");
    let messages = desk.messages(&id);
    assert_eq!(messages.last().unwrap(), "user: And the shore?");
    assert_eq!(messages.len(), 3);
    desk.close();
}

#[test]
fn a_chat_goes_on_in_a_copy_that_jdesk_runs() {
    let home = Home::new();
    let mut pond = session("claude", "Pond", &home.folder(), 3);
    home.write(std::slice::from_ref(&pond));
    let mut desk = home.open_with_limit("1");
    refresh(&mut desk);
    let id = open_chat_of(&mut desk, "Pond");
    let prompt = json!({ "chat_id": id, "text": "And the other end?" });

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
    let id = open_chat_of(&mut desk, "Pond");
    assert!(listed(&mut desk, "Lake").is_some());

    desk.client.result("chat.delete", json!({ "chat_id": id }));
    home.write(&[pond]);
    refresh(&mut desk);
    let list = desk.client.result("chats.list", json!({}));
    assert_eq!(rows_of(&list, "outside_session"), Vec::<Value>::new());
    assert_eq!(rows_of(&list, "chat"), Vec::<Value>::new());
    desk.close();
}

fn send(desk: &mut Desk, id: &str, text: &str) -> Value {
    let prompt = json!({ "chat_id": id, "text": text });
    desk.client.ask("chat.prompt", prompt)
}

/// Waits until the chat's last message is this one of the agent, and nothing runs.
fn wait_for_answer(desk: &mut Desk, id: &str, text: &str) {
    let last = format!("agent: {text}");
    desk.wait_until(|desk| desk.messages(id).last() == Some(&last));
    desk.wait_for_state(id, "idle");
}

#[test]
fn a_prompt_goes_into_the_same_session_once_no_other_program_has_it_open() {
    let home = Home::new();
    home.write(&[session("claude", "Pond", &home.folder(), 3)]);
    let mut desk = home.open();
    refresh(&mut desk);
    let id = open_chat_of(&mut desk, "Pond");

    home.set_open(&["Other", "Pond"]);
    let refused = send(&mut desk, &id, "And the middle?");
    assert_eq!(code(&refused), "open_elsewhere");
    assert_eq!(desk.waiting(&id), Vec::<Value>::new());
    assert_eq!(home.times_resumed(), 0);
    home.add_turn("Pond", "10", "From the terminal.");
    home.set_open(&["Other"]);

    send(&mut desk, &id, "And the middle?");
    wait_for_answer(&mut desk, &id, "Three metres.");
    let all = [
        "How deep is it?",
        "Pond is two metres deep.",
        "From the terminal.",
        "Noted.",
        "And the middle?",
        "Three metres.",
    ];
    assert_eq!(home.texts("Pond"), all);
    let texts = |desk: &mut Desk| -> Vec<Value> {
        let messages = desk.rows(&id, "message").into_iter();
        messages.map(|message| message["text"].clone()).collect()
    };
    assert_eq!(texts(&mut desk), all);
    // It is the same chat in the list, and the session is not listed beside it.
    refresh(&mut desk);
    let row = listed(&mut desk, "Pond").unwrap();
    assert_eq!(row["chat_id"], json!(id));
    follow(&mut desk, json!(id));
    thread::sleep(Duration::from_millis(2_500));
    assert_eq!(texts(&mut desk), all);
    assert_eq!(sources(&mut desk, &id).len(), 2);
    desk.close();
}

#[test]
fn a_session_from_outside_is_told_of_jdesk_once_and_no_chat_shows_it() {
    let home = Home::new();
    home.write(&[session("claude", "Pond", &home.folder(), 3)]);
    let mut desk = home.open();
    refresh(&mut desk);
    let id = open_chat_of(&mut desk, "Pond");
    send(&mut desk, &id, "And the middle?");
    wait_for_answer(&mut desk, &id, "Three metres.");
    assert_eq!(home.times_told("Pond"), 1);

    // The turn of the other program makes a new part of the chat, in the same session.
    home.add_turn("Pond", "10", "From the terminal.");
    send(&mut desk, &id, "And the banks?");
    wait_for_answer(&mut desk, &id, "Steep ones.");
    assert_eq!(home.times_told("Pond"), 1);
    let said = desk.messages(&id);
    assert_eq!(said.len(), 8, "{said:?}");
    desk.close();

    // Another copy of jdesk has only the history to go by.
    let mut other = home.open();
    refresh(&mut other);
    let id = open_chat_of(&mut other, "Pond");
    assert_eq!(other.messages(&id), said);
    other.close();
}

const CLAUDE_SESSION: &str = "ac440538-10a7-4b54-a58c-5062853ca951";

fn claude_transcript(home: &Home) -> std::path::PathBuf {
    let project = home.parent.path().join("claude-config/projects/pond");
    fs::create_dir_all(&project).unwrap();
    let file = project.join(format!("{CLAUDE_SESSION}.jsonl"));
    fs::write(
        &file,
        "{\"type\":\"user\",\"message\":{\"role\":\"user\",\"content\":\"A pond.\"}}\n",
    )
    .unwrap();
    file
}

#[test]
fn an_unchanged_claude_transcript_needs_no_read_before_the_next_prompt() {
    let home = Home::new();
    let transcript = claude_transcript(&home);
    let subagents = transcript.with_extension("").join("subagents");
    fs::create_dir_all(&subagents).unwrap();
    for number in 0..3_000 {
        fs::write(subagents.join(format!("agent-{number}.jsonl")), "{}\n").unwrap();
    }
    home.write(&[session("claude", CLAUDE_SESSION, &home.folder(), 3)]);
    let mut desk = home.open();
    refresh(&mut desk);
    let id = open_chat_of(&mut desk, CLAUDE_SESSION);
    send(&mut desk, &id, "And the middle?");
    wait_for_answer(&mut desk, &id, "Three metres.");
    let before = home.times_read(CLAUDE_SESSION);

    send(&mut desk, &id, "And the banks?");
    wait_for_answer(&mut desk, &id, "Steep ones.");
    assert_eq!(home.times_read(CLAUDE_SESSION), before);
    desk.close();
}

#[test]
fn a_claude_write_in_the_same_second_is_brought_in() {
    a_changed_claude_transcript_is_brought_in(800_000_000);
}

#[test]
fn a_claude_write_with_an_earlier_time_is_brought_in() {
    a_changed_claude_transcript_is_brought_in(200_000_000);
}

fn a_changed_claude_transcript_is_brought_in(changed_nanoseconds: u32) {
    let home = Home::new();
    let transcript = claude_transcript(&home);
    let set_time = |nanoseconds| {
        let written = std::time::UNIX_EPOCH + Duration::new(1_700_000_000, nanoseconds);
        fs::File::open(&transcript)
            .unwrap()
            .set_times(fs::FileTimes::new().set_modified(written))
            .unwrap();
    };
    set_time(500_000_000);
    home.write(&[session("claude", CLAUDE_SESSION, &home.folder(), 3)]);
    let mut desk = home.open();
    refresh(&mut desk);
    let id = open_chat_of(&mut desk, CLAUDE_SESSION);
    send(&mut desk, &id, "And the middle?");
    wait_for_answer(&mut desk, &id, "Three metres.");

    home.add_turn(CLAUDE_SESSION, "10", "From the terminal.");
    let original = fs::read_to_string(&transcript).unwrap();
    fs::write(&transcript, original.replace("A pond.", "A lake.")).unwrap();
    set_time(changed_nanoseconds);

    send(&mut desk, &id, "And the banks?");
    wait_for_answer(&mut desk, &id, "Steep ones.");
    assert!(
        desk.messages(&id)
            .contains(&"user: From the terminal.".to_string())
    );
    assert_eq!(home.times_resumed(), 2);
    desk.close();
}

#[test]
fn typing_in_an_asleep_shared_chat_leaves_its_session_alone() {
    let home = Home::new();
    home.write(&[session("claude", CLAUDE_SESSION, &home.folder(), 3)]);
    let mut desk = home.open();
    refresh(&mut desk);
    let id = open_chat_of(&mut desk, CLAUDE_SESSION);
    send(&mut desk, &id, "And the middle?");
    wait_for_answer(&mut desk, &id, "Three metres.");
    desk.helper.restart();
    desk.client = desk.helper.connect();

    let before = home.times_read(CLAUDE_SESSION);
    desk.client.result("chat.wake", json!({ "chat_id": id }));
    assert_eq!(home.times_read(CLAUDE_SESSION), before);
    send(&mut desk, &id, "And the banks?");
    wait_for_answer(&mut desk, &id, "Steep ones.");
    desk.close();
}

#[test]
fn typing_in_an_awake_chat_does_not_wait_for_a_history_read() {
    let home = Home::new();
    home.write(&[session("claude", "Pond", &home.folder(), 3)]);
    let mut desk = home.open();
    refresh(&mut desk);
    let id = open_chat_of(&mut desk, "Pond");
    send(&mut desk, &id, "And the middle?");
    wait_for_answer(&mut desk, &id, "Three metres.");

    let hold = home.parent.path().join("hold-read");
    let session_id = listed(&mut desk, "Pond").unwrap()["id"].clone();
    let mut reader = desk.helper.connect();
    let mut typing = desk.helper.connect();
    let before = home.times_read("Pond");
    fs::write(&hold, "").unwrap();

    let wake = thread::scope(|scope| {
        let read = scope.spawn(move || reader.result("outside.read", json!({ "id": session_id })));
        desk.wait_until(|_| home.times_read("Pond") > before);
        let (finished, answer) = std::sync::mpsc::channel();
        scope.spawn(move || {
            let wake = typing.ask("chat.wake", json!({ "chat_id": id }));
            let _ = finished.send(wake);
        });
        let wake = answer.recv_timeout(Duration::from_secs(2));
        fs::remove_file(hold).unwrap();
        read.join().unwrap();
        wake
    });

    assert!(wake.unwrap()["error"].is_null());
    desk.close();
}

#[test]
fn an_agent_that_is_awake_starts_again_when_another_program_has_added_a_turn() {
    let home = Home::new();
    home.write(&[session("claude", "Pond", &home.folder(), 3)]);
    let mut desk = home.open();
    refresh(&mut desk);
    let id = open_chat_of(&mut desk, "Pond");
    send(&mut desk, &id, "And the middle?");
    wait_for_answer(&mut desk, &id, "Three metres.");
    send(&mut desk, &id, "And the middle?");
    desk.wait_until(|desk| desk.statuses(&id).len() == 3);
    desk.wait_for_state(&id, "idle");
    assert_eq!(home.times_resumed(), 1);

    home.add_turn("Pond", "10", "From the terminal.");
    send(&mut desk, &id, "And the banks?");
    wait_for_answer(&mut desk, &id, "Steep ones.");
    assert_eq!(home.times_resumed(), 2);
    let texts = home.texts("Pond");
    assert_eq!(texts.len(), 10);
    assert_eq!(
        texts[6..],
        [
            "From the terminal.",
            "Noted.",
            "And the banks?",
            "Steep ones."
        ]
    );
    assert_eq!(desk.messages(&id).len(), 10);
    desk.close();
}

#[test]
fn turns_of_jdesk_that_the_session_has_lost_stay_and_nothing_is_there_twice() {
    let home = Home::new();
    home.write(&[session("claude", "Pond", &home.folder(), 3)]);
    let mut desk = home.open();
    refresh(&mut desk);
    let id = open_chat_of(&mut desk, "Pond");
    let before = home.session("Pond");
    send(&mut desk, &id, "And the middle?");
    wait_for_answer(&mut desk, &id, "Three metres.");

    // A program that knew nothing of the turn goes on from the place before it.
    home.write(&[before]);
    home.add_turn("Pond", "10", "From an old terminal.");
    let mut lost = home.session("Pond");
    lost["forgets_cursors"] = json!(true);
    home.write(&[lost]);
    follow(&mut desk, json!(id));
    let all = [
        "user: How deep is it?",
        "agent: Pond is two metres deep.",
        "user: And the middle?",
        "agent: Three metres.",
        "user: From an old terminal.",
        "agent: Noted.",
    ];
    wait_for_answer(&mut desk, &id, "Noted.");
    assert_eq!(desk.messages(&id), all);
    thread::sleep(Duration::from_millis(2_500));
    assert_eq!(desk.messages(&id), all);
    desk.close();
}

#[test]
fn a_look_that_fails_holds_a_waiting_prompt_until_it_is_sent_again() {
    let home = Home::new();
    home.write(&[session("claude", "Pond", &home.folder(), 3)]);
    let mut desk = home.open();
    refresh(&mut desk);
    let id = open_chat_of(&mut desk, "Pond");
    let list = home.parent.path().join("open.json");
    fs::write(&list, "no list").unwrap();
    let refused = send(&mut desk, &id, "Slowly now.");
    assert_eq!(code(&refused), "open_elsewhere");

    home.set_open(&[]);
    send(&mut desk, &id, "Slowly now.");
    desk.wait_until(|desk| {
        desk.messages(&id)
            .last()
            .is_some_and(|last| last.contains("Very"))
    });
    send(&mut desk, &id, "And the banks?");
    fs::remove_file(&list).unwrap();
    let held = desk.wait_for_chat(&id, |chat| chat["queue_held"] == true);
    assert_eq!(held["queue_held_reason"], "open_elsewhere");
    let release = json!({ "chat_id": id });
    let refused = desk.client.ask("chat.releaseQueue", release.clone());
    assert_eq!(code(&refused), "open_elsewhere");
    assert_eq!(desk.waiting(&id).len(), 1);

    home.set_open(&[]);
    desk.client.result("chat.releaseQueue", release);
    wait_for_answer(&mut desk, &id, "Steep ones.");
    assert_eq!(home.texts("Pond").len(), 6);
    desk.close();
}

#[test]
fn a_message_goes_into_a_shared_turn_only_while_no_other_program_has_the_session() {
    let home = Home::new();
    home.write(&[session("claude", "Pond", &home.folder(), 3)]);
    let mut desk = home.open();
    refresh(&mut desk);
    let id = open_chat_of(&mut desk, "Pond");
    let into_turn = |desk: &mut Desk, text: &str| {
        let prompt = json!({ "chat_id": id, "text": text, "into_turn": true });
        desk.client.result("chat.prompt", prompt);
    };
    send(&mut desk, &id, "Slowly now.");
    desk.wait_until(|desk| desk.messages(&id).len() == 4);
    into_turn(&mut desk, "Is it cold?");
    desk.wait_until(|desk| desk.trace_has(&id, "from_agent", "injected"));
    home.set_open(&["Pond"]);
    into_turn(&mut desk, "And the banks?");
    let held = desk.wait_for_chat(&id, |chat| chat["queue_held"] == true);
    assert_eq!(held["queue_held_reason"], "open_elsewhere");
    assert_eq!(held["queue"].as_array().unwrap().len(), 1);
    assert_eq!(held["queue"][0]["text"], "And the banks?");
    assert_eq!(desk.messages(&id).last().unwrap(), "user: Is it cold?");

    home.set_open(&[]);
    let release = json!({ "chat_id": id });
    desk.client.result("chat.releaseQueue", release);
    wait_for_answer(&mut desk, &id, "Steep ones.");
    assert_eq!(desk.messages(&id).len(), 7);
    desk.close();
}

/// A process of another program that has the session open. It ends with the test.
struct Holder {
    process: Child,
}

impl Holder {
    /// `script` is what it does. Its program is a shell under another name, with no terminal.
    fn start(home: &Home, script: &str) -> Holder {
        let folder = home.parent.path().join("claude-programs");
        fs::create_dir_all(&folder).unwrap();
        let program = folder.join("agent");
        if !program.exists() {
            let copied = Command::new("install")
                .args(["-m", "755", "/bin/bash"])
                .arg(&program)
                .status();
            assert!(copied.unwrap().success());
        }
        let process = Command::new("setsid")
            .arg(program)
            .args(["-c", script])
            .spawn()
            .unwrap();
        let holder = Holder { process };
        holder.say(home, "idle");
        holder
    }

    /// Lists it as the one that has the session open.
    fn say(&self, home: &Home, status: &str) {
        let listed = json!([{
            "pid": self.process.id(), "sessionId": "Pond", "startedAt": 1_798_624_000_000_i64, "status": status,
        }]);
        fs::write(home.parent.path().join("open.json"), listed.to_string()).unwrap();
    }

    fn has_ended(&mut self) -> bool {
        self.process.try_wait().unwrap().is_some()
    }
}

impl Drop for Holder {
    fn drop(&mut self) {
        let _ = self.process.kill();
        let _ = self.process.wait();
    }
}

fn closable(desk: &mut Desk, id: &str) -> Value {
    let params = json!({ "chat_id": id });
    desk.client.result("outside.holder", params)["closable"].clone()
}

fn close_holder(desk: &mut Desk, id: &str, holder: &Value) -> Value {
    let params = json!({ "chat_id": id, "holder": holder });
    desk.client.ask("outside.close", params)
}

const WAITS: &str = "read -t 60 <> <(:)";

#[test]
fn an_idle_program_is_closed_for_a_prompt_and_only_the_one_that_was_named() {
    let home = Home::new();
    home.write(&[session("claude", "Pond", &home.folder(), 3)]);
    let mut desk = home.open();
    refresh(&mut desk);
    let id = open_chat_of(&mut desk, "Pond");

    let mut first = Holder::start(&home, WAITS);
    desk.wait_until(|desk| closable(desk, &id).is_string());
    let name = closable(&mut desk, &id);
    let mut second = Holder::start(&home, WAITS);
    desk.wait_until(|desk| closable(desk, &id).is_string());
    let refused = close_holder(&mut desk, &id, &name);
    assert_eq!(code(&refused), "open_elsewhere");
    assert!(!first.has_ended() && !second.has_ended());

    assert_eq!(
        code(&send(&mut desk, &id, "And the middle?")),
        "open_elsewhere"
    );
    let name = closable(&mut desk, &id);
    assert_eq!(close_holder(&mut desk, &id, &name)["result"], json!({}));
    assert!(second.has_ended() && !first.has_ended());
    send(&mut desk, &id, "And the middle?");
    wait_for_answer(&mut desk, &id, "Three metres.");
    desk.close();
}

#[test]
fn a_program_that_works_or_runs_a_command_is_left_alone_and_one_that_stays_is_told() {
    let home = Home::new();
    home.write(&[session("claude", "Pond", &home.folder(), 3)]);
    let mut desk = home.open();
    refresh(&mut desk);
    let id = open_chat_of(&mut desk, "Pond");

    let mut stubborn = Holder::start(&home, &format!("trap '' TERM; {WAITS}"));
    desk.wait_until(|desk| closable(desk, &id).is_string());
    let name = closable(&mut desk, &id);
    stubborn.say(&home, "busy");
    assert_eq!(closable(&mut desk, &id), Value::Null);
    let refused = close_holder(&mut desk, &id, &name);
    assert_eq!(code(&refused), "open_elsewhere");
    stubborn.say(&home, "idle");
    let refused = close_holder(&mut desk, &id, &name);
    assert_eq!(code(&refused), "not_closed");
    assert!(!stubborn.has_ended());

    let _runs_command = Holder::start(&home, "/bin/sh -c 'sleep 60; true'; true");
    thread::sleep(Duration::from_millis(300));
    assert_eq!(closable(&mut desk, &id), Value::Null);
    desk.close();
}

fn chosen(desk: &mut Desk, id: &str) -> Value {
    let chat = desk.chat(id);
    json!([chat["model"], chat["effort"]])
}

#[test]
fn a_chat_goes_on_with_what_its_session_last_ran_on_until_the_user_picks() {
    let home = Home::new();
    let mut weir = session("codex", "Weir", &home.folder(), 3);
    weir["model"] = json!("large");
    weir["effort"] = json!("high");
    home.write(std::slice::from_ref(&weir));
    let mut desk = home.open();
    refresh(&mut desk);
    let id = open_chat_of(&mut desk, "Weir");
    desk.wait_until(|desk| chosen(desk, &id) == json!(["large", "high"]));

    // The other program goes on with another model, and the chat is not opened again before the prompt.
    weir["model"] = json!("small");
    home.write(std::slice::from_ref(&weir));
    send(&mut desk, &id, "And the middle?");
    wait_for_answer(&mut desk, &id, "Three metres.");
    let asked = fs::read_to_string(home.parent.path().join("asked.txt")).unwrap();
    let asked: Value = serde_json::from_str(asked.lines().last().unwrap()).unwrap();
    assert_eq!(asked["chosen"]["model"], "small");
    assert_eq!(asked["chosen"]["reasoning_effort"], "high");
    desk.close();
}

#[test]
fn a_model_that_the_user_picked_stays_and_one_that_is_no_longer_offered_is_left_out() {
    let home = Home::new();
    let mut weir = session("codex", "Weir", &home.folder(), 3);
    weir["model"] = json!("retired");
    weir["effort"] = json!("high");
    home.write(std::slice::from_ref(&weir));
    let mut desk = home.open();
    refresh(&mut desk);
    let id = open_chat_of(&mut desk, "Weir");
    desk.wait_until(|desk| chosen(desk, &id) == json!([null, "high"]));

    let pick = json!({ "chat_id": id, "option": "model", "value": "large" });
    desk.client.result("chat.setOption", pick);
    weir["model"] = json!("small");
    weir["effort"] = json!("low");
    home.write(&[weir]);
    open_chat_of(&mut desk, "Weir");
    desk.wait_until(|desk| chosen(desk, &id) == json!(["large", "low"]));
    desk.close();
}

#[test]
fn codex_tells_by_its_refusal_that_another_program_has_the_session() {
    let home = Home::new();
    let mut weir = session("codex", "Weir", &home.folder(), 3);
    weir["is_locked"] = json!(true);
    home.write(std::slice::from_ref(&weir));
    let mut desk = home.open();
    refresh(&mut desk);
    let id = open_chat_of(&mut desk, "Weir");
    let refused = send(&mut desk, &id, "And the middle?");
    assert_eq!(code(&refused), "open_elsewhere");
    assert_eq!(desk.chat(&id)["last_error"], Value::Null);

    weir["is_locked"] = json!(false);
    home.write(&[weir]);
    send(&mut desk, &id, "And the middle?");
    wait_for_answer(&mut desk, &id, "Three metres.");
    assert_eq!(home.texts("Weir").len(), 4);
    desk.close();
}

#[test]
fn a_process_of_antigravity_in_the_folder_counts_as_having_the_session_open() {
    let home = Home::new();
    home.write(&[session("antigravity", "Lake", &home.folder(), 3)]);
    let mut desk = home.open();
    refresh(&mut desk);
    let id = open_chat_of(&mut desk, "Lake");
    let program = home.parent.path().join("agy");
    // A shell runs under any name. The small programs of some Linuxes are one program that goes by its name.
    std::os::unix::fs::symlink("/bin/sh", &program).unwrap();
    let mut terminal = std::process::Command::new(&program)
        .args(["-c", "read line"])
        .stdin(std::process::Stdio::piped())
        .current_dir(home.folder())
        .spawn()
        .unwrap();
    let refused = send(&mut desk, &id, "And the middle?");
    terminal.kill().unwrap();
    terminal.wait().unwrap();
    assert_eq!(code(&refused), "open_elsewhere");

    home.add_turn("Lake", "10", "From the terminal.");
    send(&mut desk, &id, "And the middle?");
    wait_for_answer(&mut desk, &id, "Three metres.");
    assert_eq!(home.texts("Lake").len(), 6);
    // The copy from before the terminal's turn is there too, hidden.
    let shown = ["load", "load", "live"];
    let copies = sources(&mut desk, &id);
    assert_eq!(
        copies.iter().map(|copy| &copy[0]).collect::<Vec<_>>(),
        shown
    );
    assert_eq!(copies[0][1], true);
    assert_eq!(desk.messages(&id).len(), 2 + 6);

    // The agent's time for the session has moved, and all that is in it is known.
    send(&mut desk, &id, "And the banks?");
    wait_for_answer(&mut desk, &id, "Steep ones.");
    assert_eq!(desk.messages(&id).len(), 2 + 8);
    assert_eq!(sources(&mut desk, &id).len(), 3);

    home.add_turn("Lake", "11", "From the terminal again.");
    send(&mut desk, &id, "And the middle?");
    desk.wait_for_state(&id, "idle");
    assert_eq!(desk.messages(&id).len(), 2 + 12);
    desk.close();
}

/// A session of one turn with a thought, a command and an answer.
fn busy_session(id: &str, folder: &Path, minute: u32) -> Value {
    let mut busy = session("claude", id, folder, minute);
    let call = json!({ "sessionUpdate": "tool_call", "toolCallId": "m", "title": "Measure", "status": "completed" });
    let image = json!({ "sessionUpdate": "agent_message_chunk", "messageId": "3", "content": { "type": "image", "mimeType": "image/png", "data": "AAAA" } });
    busy["updates"] = json!([
        asks("1", "How deep is it?"),
        chunk("agent_thought_chunk", "2", "A rope would do."),
        call,
        image,
        answers("4", &format!("{id} is two metres deep.")),
    ]);
    busy
}

fn chat_of(desk: &mut Desk, id: &str) -> Option<String> {
    let session = listed(desk, id)?;
    session["chat_id"].as_str().map(str::to_string)
}

fn wait_for_reads(desk: &mut Desk, done: u32, total: u32) {
    let wanted = json!({ "done": done, "total": total });
    desk.wait_until(|desk| {
        let settings = desk.client.result("settings.get", json!({}));
        settings["older_chats"] == wanted
    });
}

#[test]
fn a_session_that_nobody_opened_is_a_chat_with_its_messages_and_gets_the_rest_when_it_is_opened() {
    let home = Home::new();
    home.write(&[
        busy_session("Pond", &home.folder(), 3),
        busy_session("Weir", &home.folder(), 5),
        session("antigravity", "Lake", &home.folder(), 4),
    ]);
    let mut desk = home.open_reading("3");
    refresh(&mut desk);
    wait_for_reads(&mut desk, 2, 2);
    let pond = chat_of(&mut desk, "Pond").unwrap();
    assert_eq!(chat_of(&mut desk, "Lake"), None);
    let said = ["user: How deep is it?", "agent: Pond is two metres deep."];
    assert_eq!(desk.messages(&pond), said);
    assert_eq!(desk.rows(&pond, "tool_call"), Vec::<Value>::new());
    let find = json!({ "text": "pond two metres" });
    // The index is a file of its own, which is saved a moment after the rows.
    desk.wait_until(|desk| {
        let found = desk.client.result("search.find", find.clone());
        !found["results"][0].is_null()
    });
    let found = desk.client.result("search.find", find.clone());
    let hit = found["results"][0]["hit"].clone();
    assert_eq!(found["results"][0]["chat_id"], json!(pond));

    let rename = json!({ "chat_id": pond, "title": "My pond" });
    desk.client.result("chat.rename", rename);
    let archive = json!({ "chat_id": pond, "archived": true });
    desk.client.result("chat.archive", archive);
    let before = desk.chat(&pond);
    follow(&mut desk, json!(pond));
    desk.wait_until(|desk| desk.rows(&pond, "tool_call").len() == 1);
    let after = desk.chat(&pond);
    for column in [
        "title_by_user",
        "archived_at",
        "last_activity_at",
        "activity_change",
    ] {
        assert_eq!(after[column], before[column], "{column}");
    }
    assert_eq!(after["last_activity_at"], 1_798_624_980_000_i64);
    assert_eq!(desk.messages(&pond).len(), 4);
    assert_eq!(sources(&mut desk, &pond), [json!(["read", false, false])]);
    // The result that was found before still leads to its message.
    desk.wait_until(|desk| {
        let found = desk.client.result("search.find", find.clone());
        let first = &found["results"][0];
        first["count"] == 1 && first["hit"]["message_id"] == hit["message_id"]
    });
    desk.close();
}

#[test]
fn a_prompt_in_a_chat_that_has_messages_only_waits_for_the_rest() {
    let home = Home::new();
    home.write(&[busy_session("Pond", &home.folder(), 3)]);
    let mut desk = home.open_reading("3");
    refresh(&mut desk);
    wait_for_reads(&mut desk, 1, 1);
    let id = chat_of(&mut desk, "Pond").unwrap();
    send(&mut desk, &id, "And the middle?");
    wait_for_answer(&mut desk, &id, "Three metres.");
    assert_eq!(desk.rows(&id, "tool_call").len(), 1);
    assert_eq!(desk.messages(&id).len(), 6);
    assert_eq!(home.texts("Pond").len(), 5);
    desk.close();
}

#[test]
fn the_background_leaves_a_session_that_failed_until_it_changes_and_goes_on_after_a_restart() {
    let home = Home::new();
    let mut weir = session("claude", "Weir", &home.folder(), 5);
    weir["is_broken"] = json!(true);
    let pond = session("claude", "Pond", &home.folder(), 3);
    home.write(&[weir.clone(), pond.clone()]);
    let mut desk = home.open_reading("3");
    refresh(&mut desk);
    wait_for_reads(&mut desk, 2, 2);
    refresh(&mut desk);
    wait_for_reads(&mut desk, 2, 2);
    thread::sleep(Duration::from_millis(700));
    assert_eq!([home.times_read("Weir"), home.times_read("Pond")], [1, 1]);
    assert_eq!(chat_of(&mut desk, "Weir"), None);

    // What is new is not read while it is off, and is after a restart with it on.
    read_older(&mut desk, false);
    weir["is_broken"] = json!(false);
    weir["updated_at"] = json!("2026-12-30T11:00:00Z");
    home.write(&[weir, pond]);
    refresh(&mut desk);
    thread::sleep(Duration::from_millis(700));
    assert_eq!(home.times_read("Weir"), 1);
    let mut settings = desk.client.result("settings.get", json!({}))["settings"].clone();
    settings["read_older_chats"] = Value::Null;
    desk.database()
        .execute("UPDATE settings SET settings = ?1", [settings.to_string()])
        .unwrap();
    desk.helper.restart();
    desk.client = desk.helper.connect();
    desk.wait_until(|desk| chat_of(desk, "Weir").is_some());
    assert_eq!([home.times_read("Weir"), home.times_read("Pond")], [2, 1]);
    desk.close();
}

#[test]
fn a_session_that_was_not_read_can_be_archived_and_is_read_when_it_is_opened() {
    let home = Home::new();
    home.write(&[session("antigravity", "Lake", &home.folder(), 3)]);
    let mut desk = home.open();
    refresh(&mut desk);
    let row = listed(&mut desk, "Lake").unwrap();
    desk.client
        .result("outside.archive", json!({ "id": row["id"] }));
    let id = chat_of(&mut desk, "Lake").unwrap();
    let chat = desk.chat(&id);
    assert!(chat["archived_at"].is_i64());
    assert_eq!(chat["title"], "Title of Lake");
    assert_eq!(chat["last_activity_at"], 1_798_624_980_000_i64);
    assert_eq!(desk.messages(&id), Vec::<String>::new());

    let restore = json!({ "chat_id": id, "archived": false });
    desk.client.result("chat.archive", restore);
    follow(&mut desk, json!(id));
    desk.wait_until(|desk| desk.messages(&id).len() == 2);
    assert_eq!(sources(&mut desk, &id), [json!(["load", false, false])]);
    desk.close();
}

/// Waits until the chat was looked through at least twice more.
fn wait_for_two_reads(desk: &mut Desk, home: &Home, id: &str) {
    let before = home.times_read(id);
    desk.wait_until(|_| home.times_read(id) >= before + 3);
}

#[test]
fn a_turn_of_jdesk_is_there_once_however_it_was_sent_and_however_it_ended() {
    let home = Home::new();
    home.write(&[session("claude", "Pond", &home.folder(), 3)]);
    let mut desk = home.open();
    refresh(&mut desk);
    let id = open_chat_of(&mut desk, "Pond");
    follow(&mut desk, json!(id));
    let mut all = vec![
        "user: How deep is it?".to_string(),
        "agent: Pond is two metres deep.".to_string(),
    ];
    let wait = |desk: &mut Desk| {
        desk.wait_for_chat(&id, |chat| {
            chat["state"] == "idle" && chat["queue"] == json!([])
        });
    };
    let mut check = |desk: &mut Desk, new: &[&str]| {
        all.extend(new.iter().map(|text| text.to_string()));
        wait_for_two_reads(desk, &home, "Pond");
        assert_eq!(desk.messages(&id), all);
        assert_eq!(sources(desk, &id).len(), 2);
    };

    send(&mut desk, &id, "And the other end?");
    wait(&mut desk);
    // The second one waits in the queue.
    send(&mut desk, &id, "Slowly now.");
    send(&mut desk, &id, "And the middle?");
    wait(&mut desk);
    send(&mut desk, &id, "/depth");
    wait(&mut desk);
    let sign_in = desk.helper.sign_in();
    let image = include_bytes!("../../../ui/static/icon-192.png");
    let uploaded = desk.helper.upload(&sign_in, image);
    let uploaded: Value = serde_json::from_str(&uploaded.body).unwrap();
    let file = json!({ "hash": uploaded["hash"], "name": "a.png", "mime_type": "image/png", "size": image.len() });
    let with_image = json!({ "chat_id": id, "text": "What is on it?", "attachments": [file] });
    desk.client.result("chat.prompt", with_image);
    wait(&mut desk);
    let sent = [
        "user: And the other end?",
        "agent: One metre.",
        "user: Slowly now.",
        "agent: Very well.",
        "user: And the middle?",
        "agent: Three metres.",
        "user: /depth",
        "agent: Two metres.",
        "user: What is on it?",
        "thought: A picture.",
        "agent: A heron.",
    ];
    check(&mut desk, &sent);

    let cancel = |desk: &mut Desk, text: &str| {
        send(desk, &id, text);
        desk.wait_until(|desk| {
            desk.messages(&id)
                .last()
                .is_some_and(|last| last.contains(text) || last == "agent: With ")
        });
        let running = |desk: &mut Desk| {
            desk.rows(&id, "turn")
                .into_iter()
                .find(|turn| turn["status"] == "running")
        };
        desk.wait_until(|desk| running(desk).is_some());
        let turn = running(desk).unwrap();
        desk.client.result(
            "chat.cancel",
            json!({ "chat_id": id, "turn_id": turn["id"] }),
        );
    };
    cancel(&mut desk, "Fill it.");
    wait(&mut desk);
    cancel(&mut desk, "Drain it.");
    wait(&mut desk);
    check(
        &mut desk,
        &["user: Fill it.", "agent: With ", "user: Drain it."],
    );
    // What Claude writes after a cancelled turn, once the session is opened again.
    let mut pond = home.session("Pond");
    let updates = pond["updates"].as_array_mut().unwrap();
    updates.push(asks("mark", "[Request interrupted by user]"));
    updates.push(answers("filler", "No response requested."));
    home.write(&[pond]);
    check(&mut desk, &[]);
    desk.close();
}
