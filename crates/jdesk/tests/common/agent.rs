//! A helper whose chats run the fake agent, and what a test asks about one of them.

// Each file of tests uses its own part of this.
#![allow(dead_code)]

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::OnceLock;
use std::thread;
use std::time::{Duration, Instant};

use rusqlite::Connection;
use serde_json::{Value, json};

use crate::browser::{Client, Helper};

const LONGEST_WAIT: Duration = Duration::from_secs(30);

/// The program of the fake agent. Cargo builds a program for the tests of its own crate only.
pub fn fake_agent() -> String {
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

/// Settings that put a program of the test before the real one of that name, for the helper and for its login shell.
/// The folder keeps the program.
pub fn with_program(folder: &Path, name: &str, body: &str) -> Vec<(&'static str, String)> {
    let path = format!("{}:/usr/bin:/bin", folder.display());
    let shell = format!("PATH={path}\nexport PATH\neval \"$2\"");
    for (name, body) in [(name, body), ("shell", &shell)] {
        let text = folder.join(format!("{name}.text"));
        fs::write(&text, format!("#!/bin/sh\n{body}\n")).unwrap();
        // Linux refuses to run a file that is open for writing, and a process that another test starts at this moment
        // would hold it open.
        let installed = Command::new("install")
            .args(["-m", "755"])
            .args([text, folder.join(name)])
            .status();
        assert!(installed.unwrap().success());
    }
    let shell = folder.join("shell").display().to_string();
    vec![("PATH", path), ("SHELL", shell)]
}

/// A helper with a signed-in client. When it goes, no scope and no process of its chats may be left.
pub struct Desk {
    pub helper: Helper,
    pub client: Client,
    /// How long something may take to happen.
    longest_wait: Duration,
}

impl Desk {
    pub fn open() -> Desk {
        Desk::open_with(Vec::new())
    }

    pub fn open_with(mut settings: Vec<(&'static str, String)>) -> Desk {
        settings.push(("JDESK_FAKE_AGENT", fake_agent()));
        Desk::open_as_set(settings, LONGEST_WAIT)
    }

    /// Opens a helper whose fake agent does what this script says in a folder with no script of its own.
    /// The folder that is given keeps the script.
    pub fn open_with_script(home: &Path, script: &Value, limit: &str) -> Desk {
        fs::write(home.join("fake-agent.json"), script.to_string()).unwrap();
        Desk::open_with(vec![
            ("FAKE_AGENT_HOME", home.display().to_string()),
            ("JDESK_LIVE_LIMIT", limit.to_string()),
        ])
    }

    /// Opens a helper with these settings and no fake agent.
    pub fn open_as_set(settings: Vec<(&'static str, String)>, longest_wait: Duration) -> Desk {
        let helper = Helper::start_with(settings);
        let client = helper.connect();
        Desk {
            helper,
            client,
            longest_wait,
        }
    }

    /// Makes a working folder with this script in it.
    pub fn folder(&self, name: &str, script: &Value) -> PathBuf {
        let folder = self.helper.parent.path().join(name);
        fs::create_dir_all(&folder).unwrap();
        fs::write(folder.join("fake-agent.json"), script.to_string()).unwrap();
        folder
    }

    /// Starts a chat with Claude in a folder of its own and gives its ID.
    pub fn start_chat(&mut self, script: &Value, text: &str) -> String {
        self.start_chat_with("claude", script, text)
    }

    pub fn start_chat_with(&mut self, agent: &str, script: &Value, text: &str) -> String {
        let count = fs::read_dir(self.helper.parent.path()).unwrap().count();
        let folder = self.folder(&format!("work-{count}"), script);
        let params = json!({ "folder": folder, "agent": agent, "text": text });
        let started = self.client.result("chat.start", params);
        started["chat_id"].as_str().unwrap().to_string()
    }

    pub fn wait_until(&mut self, is_so: impl Fn(&mut Desk) -> bool) {
        let deadline = Instant::now() + self.longest_wait;
        while !is_so(self) {
            let log = crate::common::log_text(&self.helper.data());
            assert!(Instant::now() < deadline, "it never happened. {log}");
            thread::sleep(Duration::from_millis(30));
        }
    }

    /// Waits until the rows of a chat that sleeps say where its trace ends. That is written after its agent is gone.
    pub fn wait_for_kept_place(&mut self, id: &str) {
        self.wait_until(|desk| {
            let segments = desk.rows(id, "segment");
            let kept: i64 = segments
                .iter()
                .filter_map(|row| row["next_line"].as_i64())
                .sum();
            usize::try_from(kept).is_ok_and(|kept| kept == desk.trace(id).len())
        });
    }

    /// The chat's row, once `is_so` holds for it.
    pub fn wait_for_chat(&mut self, id: &str, is_so: impl Fn(&Value) -> bool) -> Value {
        let mut last = Value::Null;
        let deadline = Instant::now() + self.longest_wait;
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
        let chats = rows_of(&list, "chat");
        chats.into_iter().find(|chat| chat["id"] == id).unwrap()
    }

    /// The rows of one table that belong to the chat, oldest first.
    pub fn rows(&mut self, id: &str, table: &str) -> Vec<Value> {
        let page = self
            .client
            .result("chat.history", json!({ "chat_id": id, "limit": 200 }));
        let mut rows = rows_of(&page, table);
        // A turn's position counts within its segment. The clock is no guide, because it can jump back.
        let segments = rows_of(&page, "segment");
        let place = |row: &Value| {
            let segment = segments
                .iter()
                .find(|segment| segment["id"] == row["segment_id"]);
            let segment = segment.and_then(|segment| segment["position"].as_i64());
            (segment, row["position"].as_i64())
        };
        rows.sort_by_key(place);
        rows
    }

    /// The rows of one table that the chat list gives.
    pub fn listed(&mut self, table: &str) -> Vec<Value> {
        let list = self.client.result("chats.list", json!({}));
        rows_of(&list, table)
    }

    /// The chat's prompts that wait to be sent.
    pub fn waiting(&mut self, id: &str) -> Vec<Value> {
        self.chat(id)["queue"].as_array().unwrap().clone()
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

    /// The lines of the chat's traces as `direction line`: one segment after the other, and the lines of each in order.
    pub fn trace(&self, id: &str) -> Vec<String> {
        let folder = self.helper.data().join("trace").join(id);
        let mut segments: Vec<PathBuf> = fs::read_dir(&folder)
            .unwrap()
            .map(|file| file.unwrap().path())
            .map(|file| {
                folder.join(
                    file.file_name()
                        .unwrap()
                        .to_str()
                        .unwrap()
                        .split('.')
                        .next()
                        .unwrap(),
                )
            })
            .collect();
        segments.sort();
        segments.dedup();
        let mut lines = Vec::new();
        for segment in segments {
            for line in lines_of_segment(&segment) {
                let direction = line["direction"].as_str().unwrap();
                lines.push(format!("{direction} {}", line["line"].as_str().unwrap()));
            }
        }
        lines
    }

    /// How often the helper's log has this text.
    pub fn times_logged(&self, text: &str) -> usize {
        crate::common::log_text(&self.helper.data())
            .matches(text)
            .count()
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

    /// What `jdesk status` prints.
    pub fn status(&self) -> String {
        let mut command = crate::common::command(&self.helper.data());
        let output = command.arg("status").output().unwrap();
        String::from_utf8(output.stdout).unwrap()
    }

    /// The commands of the processes whose working folder is one of this test's.
    pub fn processes(&self) -> Vec<String> {
        self.of_each_process("cmdline")
    }

    pub fn out_of_memory_scores(&self) -> Vec<String> {
        self.of_each_process("oom_score_adj")
    }

    fn of_each_process(&self, file: &str) -> Vec<String> {
        let parent = self.helper.parent.path().canonicalize().unwrap();
        let mut found = Vec::new();
        for entry in fs::read_dir("/proc").unwrap() {
            let path = entry.unwrap().path();
            // A process that is not there any more, or is someone else's, gives an error.
            let Ok(folder) = fs::read_link(path.join("cwd")) else {
                continue;
            };
            if folder.starts_with(&parent) {
                let text = fs::read_to_string(path.join(file)).unwrap_or_default();
                found.push(text.trim().to_string());
            }
        }
        found
    }

    /// Stops the helper and checks that nothing its chats started is left and that nothing went wrong unseen.
    pub fn close(self) {
        let log = self.close_and_read_log();
        assert!(!log.contains(" error "), "{log}");
    }

    /// Does what `close` does, for a test that makes something go wrong. Gives the log.
    pub fn close_and_read_log(mut self) -> String {
        if self.helper.process.is_some() {
            self.helper.stop();
        }
        assert_eq!(self.scopes(), Vec::<String>::new());
        assert_eq!(self.processes(), Vec::<String>::new());
        crate::common::log_text(&self.helper.data())
    }

    /// A connection to the helper's database beside its own, for a test that gets in its way.
    pub fn database(&self) -> Connection {
        Connection::open(self.helper.data().join("jdesk.sqlite")).unwrap()
    }
}

/// The trace of a chat that is going to sleep moves from one file to the other, so this tries until it reads both.
fn lines_of_segment(segment: &Path) -> Vec<Value> {
    let deadline = Instant::now() + LONGEST_WAIT;
    loop {
        assert!(
            Instant::now() < deadline,
            "no trace in {}",
            segment.display()
        );
        let is_moving = segment.with_extension("jsonl.partial").exists();
        let plain = fs::read(segment.with_extension("jsonl")).unwrap_or_default();
        let compressed = fs::read(segment.with_extension("jsonl.zst")).unwrap_or_default();
        if !is_moving && !(plain.is_empty() && compressed.is_empty()) {
            let mut bytes = match compressed.is_empty() {
                true => Vec::new(),
                false => zstd::decode_all(compressed.as_slice()).unwrap(),
            };
            bytes.extend(plain);
            let text = String::from_utf8(bytes).unwrap();
            let mut lines: Vec<Value> = text
                .lines()
                .map(|line| serde_json::from_str(line).unwrap())
                .collect();
            // A line may be in both files for a moment.
            lines.dedup_by_key(|line| line["number"].clone());
            return lines;
        }
        thread::sleep(Duration::from_millis(20));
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

/// The rows of one table in a reply.
pub fn rows_of(reply: &Value, table: &str) -> Vec<Value> {
    let rows = reply["rows"].as_array().unwrap();
    let of_table = rows.iter().filter(|row| row["table"] == table);
    of_table.map(|row| row["row"].clone()).collect()
}

pub fn says(text: &str) -> Value {
    json!({ "update": {
        "sessionUpdate": "agent_message_chunk",
        "content": { "type": "text", "text": text },
    }})
}

/// A tool call that writes a whole file, up to its end.
pub fn edits(id: &str, path: &str, old: Value, new: &str, status: &str) -> Vec<Value> {
    let content = json!([{ "type": "diff", "path": path, "oldText": old, "newText": new }]);
    vec![
        json!({ "update": { "sessionUpdate": "tool_call", "toolCallId": id, "title": "Edit", "kind": "edit", "content": content } }),
        json!({ "update": { "sessionUpdate": "tool_call_update", "toolCallId": id, "status": status } }),
    ]
}

pub fn ends() -> Value {
    json!({ "end": { "stopReason": "end_turn" } })
}
