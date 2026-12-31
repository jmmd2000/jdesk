//! A helper whose chats run the fake agent, and what a test asks about one of them.

// Each file of tests uses its own part of this.
#![allow(dead_code)]

use std::fs;
use std::path::PathBuf;
use std::process::Command;
use std::sync::OnceLock;
use std::thread;
use std::time::{Duration, Instant};

use serde_json::{Value, json};

use crate::browser::{Client, Helper};

const LONGEST_WAIT: Duration = Duration::from_secs(30);

/// The program of the fake agent. Cargo builds a program for the tests of its own crate only.
fn fake_agent() -> String {
    static BUILD: OnceLock<PathBuf> = OnceLock::new();
    let program = BUILD.get_or_init(|| {
        let mut build = Command::new(env!("CARGO"));
        build.args(["build", "--quiet", "--locked", "--package", "fake-agent"]);
        if !cfg!(debug_assertions) {
            build.arg("--release");
        }
        assert!(build.status().unwrap().success());
        PathBuf::from(env!("CARGO_BIN_EXE_jdesk")).with_file_name("fake-agent")
    });
    program.display().to_string()
}

/// A helper with a signed-in client. When it goes, no scope and no process of its chats may be left.
pub struct Desk {
    pub helper: Helper,
    pub client: Client,
}

impl Desk {
    pub fn open() -> Desk {
        Desk::open_with(Vec::new())
    }

    pub fn open_with(mut settings: Vec<(&'static str, String)>) -> Desk {
        settings.push(("JDESK_FAKE_AGENT", fake_agent()));
        let helper = Helper::start_with(settings);
        let client = helper.connect();
        Desk { helper, client }
    }

    /// Makes a working folder with this script in it.
    pub fn folder(&self, name: &str, script: &Value) -> PathBuf {
        let folder = self.helper.parent.path().join(name);
        fs::create_dir_all(&folder).unwrap();
        fs::write(folder.join("fake-agent.json"), script.to_string()).unwrap();
        folder
    }

    /// Starts a chat in a folder of its own and gives its ID.
    pub fn start_chat(&mut self, script: &Value, text: &str) -> String {
        let count = fs::read_dir(self.helper.parent.path()).unwrap().count();
        let folder = self.folder(&format!("work-{count}"), script);
        let params = json!({ "folder": folder, "agent": "claude", "text": text });
        let started = self.client.result("chat.start", params);
        started["chat_id"].as_str().unwrap().to_string()
    }

    pub fn wait_until(&mut self, is_so: impl Fn(&mut Desk) -> bool) {
        let deadline = Instant::now() + LONGEST_WAIT;
        while !is_so(self) {
            let log = crate::common::log_text(&self.helper.data());
            assert!(Instant::now() < deadline, "it never happened. {log}");
            thread::sleep(Duration::from_millis(30));
        }
    }

    /// The chat's row, once `is_so` holds for it.
    pub fn wait_for_chat(&mut self, id: &str, is_so: impl Fn(&Value) -> bool) -> Value {
        let mut last = Value::Null;
        let deadline = Instant::now() + LONGEST_WAIT;
        while Instant::now() < deadline {
            last = self.chat(id);
            if is_so(&last) {
                return last;
            }
            thread::sleep(Duration::from_millis(30));
        }
        panic!("the chat never got there: {last}\n{}", self.thread_text(id));
    }

    pub fn wait_for_state(&mut self, id: &str, state: &str) -> Value {
        self.wait_for_chat(id, |chat| chat["state"] == state)
    }

    pub fn chat(&mut self, id: &str) -> Value {
        let list = self.client.result("chats.list", json!({ "limit": 200 }));
        let chats = list["chats"].as_array().unwrap();
        chats.iter().find(|chat| chat["id"] == id).unwrap().clone()
    }

    /// The rows of one table that belong to the chat, oldest first.
    pub fn rows(&mut self, id: &str, table: &str) -> Vec<Value> {
        let page = self
            .client
            .result("chat.history", json!({ "chat_id": id, "limit": 200 }));
        let mut rows: Vec<Value> = [&page["rows"], &page["related"]]
            .iter()
            .flat_map(|rows| rows.as_array().unwrap())
            .filter(|row| row["table"] == table)
            .map(|row| row["row"].clone())
            .collect();
        let place = |row: &Value| {
            let position = row["position"].as_i64().unwrap_or(0);
            (row["started_at"].as_i64().unwrap_or(0), position)
        };
        rows.sort_by_key(place);
        rows
    }

    /// The segments, turns and requests that the chat list gives with the chat's row.
    pub fn related(&mut self, table: &str) -> Vec<Value> {
        let list = self.client.result("chats.list", json!({}));
        let related = list["related"].as_array().unwrap();
        let of_table = related.iter().filter(|row| row["table"] == table);
        of_table.map(|row| row["row"].clone()).collect()
    }

    /// Each message as `role: text`.
    pub fn messages(&mut self, id: &str) -> Vec<String> {
        let line = |row: &Value| {
            format!(
                "{}: {}",
                row["role"].as_str().unwrap(),
                row["text"].as_str().unwrap()
            )
        };
        self.rows(id, "message").iter().map(line).collect()
    }

    /// Each turn's status.
    pub fn statuses(&mut self, id: &str) -> Vec<String> {
        let status = |row: &Value| row["status"].as_str().unwrap().to_string();
        self.rows(id, "turn").iter().map(status).collect()
    }

    fn thread_text(&mut self, id: &str) -> String {
        let turns = self.rows(id, "turn");
        format!(
            "{:?}\n{turns:?}\n{}",
            self.messages(id),
            crate::common::log_text(&self.helper.data())
        )
    }

    /// The lines of the chat's traces, oldest first, as `direction line`.
    /// The compressed ones are read with the `zstd` that a trace can be read with by hand.
    pub fn trace(&self, id: &str) -> Vec<String> {
        let folder = self.helper.data().join("trace").join(id);
        let mut lines = Vec::new();
        let mut files: Vec<PathBuf> = fs::read_dir(&folder)
            .unwrap()
            .map(|file| file.unwrap().path())
            .collect();
        files.sort_by_key(|file| fs::metadata(file).unwrap().created().unwrap());
        for file in files {
            let bytes = fs::read(&file).unwrap();
            let text = if file.extension().is_some_and(|end| end == "zst") {
                zstd::decode_all(bytes.as_slice()).unwrap()
            } else {
                bytes
            };
            for line in String::from_utf8(text).unwrap().lines() {
                let line: Value = serde_json::from_str(line).unwrap();
                let direction = line["direction"].as_str().unwrap();
                lines.push(format!("{direction} {}", line["line"].as_str().unwrap()));
            }
        }
        lines
    }

    pub fn trace_has(&self, id: &str, direction: &str, text: &str) -> bool {
        self.trace(id)
            .iter()
            .any(|line| line.starts_with(direction) && line.contains(text))
    }

    /// The scopes of this helper's chats.
    pub fn scopes(&self) -> Vec<String> {
        let output = Command::new("systemctl")
            .args([
                "--user",
                "list-units",
                "--all",
                "--plain",
                "--no-legend",
                "--full",
            ])
            .arg("jdesk-test-*.scope")
            .output()
            .unwrap();
        let text = String::from_utf8(output.stdout).unwrap();
        let names = text.lines().filter_map(|line| line.split(' ').next());
        // A scope has the ID of its chat in its name, and a chat's traces are in a folder of that name.
        let traces = self.helper.data().join("trace");
        let chats: Vec<String> = fs::read_dir(traces)
            .unwrap()
            .map(|chat| chat.unwrap().file_name().into_string().unwrap())
            .collect();
        names
            .filter(|name| chats.iter().any(|chat| name.contains(chat)))
            .map(str::to_string)
            .collect()
    }

    /// The processes whose working folder is one of this test's.
    pub fn processes(&self) -> Vec<String> {
        let parent = self.helper.parent.path().canonicalize().unwrap();
        let mut found = Vec::new();
        for entry in fs::read_dir("/proc").unwrap() {
            let path = entry.unwrap().path();
            // A process that is not there any more, or is someone else's, gives an error.
            let Ok(folder) = fs::read_link(path.join("cwd")) else {
                continue;
            };
            if folder.starts_with(&parent) {
                found.push(fs::read_to_string(path.join("cmdline")).unwrap_or_default());
            }
        }
        found
    }

    /// Stops the helper and checks that nothing its chats started is left.
    pub fn close(mut self) {
        self.helper.stop();
        assert_eq!(self.scopes(), Vec::<String>::new());
        assert_eq!(self.processes(), Vec::<String>::new());
    }
}

impl Drop for Desk {
    /// After a test that failed, ends what is left.
    fn drop(&mut self) {
        for scope in self.scopes() {
            let _ = Command::new("systemctl")
                .args(["--user", "stop", &scope])
                .status();
        }
    }
}

pub fn says(text: &str) -> Value {
    json!({ "update": {
        "sessionUpdate": "agent_message_chunk",
        "content": { "type": "text", "text": text },
    }})
}

pub fn ends() -> Value {
    json!({ "end": { "stopReason": "end_turn" } })
}
