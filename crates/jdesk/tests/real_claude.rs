//! Chats with the real Claude Code, through the adapter that is installed in the repo.
//!
//! They use the plan that Claude is signed in to on this PC, so nothing runs them but `pnpm test:claude`. Each prompt is
//! short and goes to the smallest model. Claude loads the user's own settings here, as it does in a terminal. So a reply
//! may hold more than the prompt asks for, and a failed test may print it.

// The lint allows `unwrap` in tests, but it can't tell that the helper functions here are test code.
#![allow(clippy::unwrap_used)]

#[path = "common/agent.rs"]
mod agent;
#[path = "common/browser.rs"]
mod browser;
mod common;

use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::thread;
use std::time::Duration;

use agent::Desk;
use serde_json::{Value, json};

const LONGEST_WAIT: Duration = Duration::from_secs(120);

/// The one folder that every chat of these tests runs in.
fn scratch() -> PathBuf {
    let set = env::var_os("JDESK_SCRATCH").filter(|path| !path.is_empty());
    let folder = set.map_or_else(
        || Path::new(&env::var_os("HOME").unwrap()).join(".local/share/jdesk-scratch"),
        PathBuf::from,
    );
    fs::create_dir_all(&folder).unwrap();
    folder
}

/// A helper with the real agents. `idle_minutes` is how long a chat may do nothing before it sleeps.
fn desk(idle_minutes: &str) -> Desk {
    let adapters = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../adapters");
    let adapters = adapters.canonicalize().unwrap();
    let mut settings = vec![
        ("JDESK_ADAPTERS", adapters.display().to_string()),
        ("JDESK_IDLE_MINUTES", idle_minutes.to_string()),
    ];
    for name in ["HOME", "PATH", "SHELL", "USER"] {
        settings.push((name, env::var(name).unwrap()));
    }
    Desk::open_as_set(settings, LONGEST_WAIT)
}

struct Chat {
    desk: Desk,
    id: String,
    prompts: usize,
}

impl Chat {
    fn start(mut desk: Desk, folder: &Path, text: &str) -> Chat {
        let params = json!({ "folder": folder, "agent": "claude", "text": text, "model": "haiku", "mode": "default" });
        let started = desk.client.result("chat.start", params);
        Chat {
            desk,
            id: started["chat_id"].as_str().unwrap().to_string(),
            prompts: 1,
        }
    }

    fn prompt(&mut self, text: &str) {
        let params = json!({ "chat_id": self.id, "text": text });
        self.desk.client.result("chat.prompt", params);
        self.prompts += 1;
    }

    fn rows(&mut self, table: &str) -> Vec<Value> {
        self.desk.rows(&self.id, table)
    }

    /// Waits until the turn of the newest prompt has ended, and nothing of it is left running.
    fn wait_for_end(&mut self) -> Value {
        let (id, prompts) = (self.id.clone(), self.prompts);
        self.desk.wait_until(|desk| {
            let chat = desk.chat(&id);
            assert_eq!(chat["queue_held"], false, "{}", chat["last_error"]);
            let turns = desk.rows(&id, "turn");
            let sent = turns.iter().filter(|turn| turn["kind"] == "prompt");
            sent.count() == prompts && turns.iter().all(|turn| turn["status"] != "running")
        });
        self.desk.wait_for_state(&id, "idle");
        self.rows("turn").pop().unwrap()
    }

    /// Everything the agent has said in the newest turn.
    fn reply(&mut self) -> String {
        let turn = self.rows("turn").pop().unwrap();
        let said = self.rows("message");
        let of_turn = said
            .iter()
            .filter(|row| row["turn_id"] == turn["id"] && row["role"] == "agent");
        of_turn.map(|row| row["text"].as_str().unwrap()).collect()
    }

    /// Waits for an approval or a question that has no answer yet.
    fn wait_for_request(&mut self, table: &str) -> Value {
        let id = self.id.clone();
        self.desk.wait_for_state(&id, table);
        let open = |row: &Value| row["answered_at"].is_null();
        self.rows(table).into_iter().find(open).unwrap()
    }

    fn answer_approval(&mut self, kind: &str) {
        let approval = self.wait_for_request("approval");
        let options = approval["options"].as_array().unwrap();
        let option = options
            .iter()
            .find(|option| option["kind"] == kind)
            .unwrap();
        let params = json!({ "id": approval["id"], "option_id": option["optionId"] });
        self.desk.client.result("approval.answer", params);
    }

    fn wait_for_sleep(&mut self) {
        self.desk.wait_until(|desk| desk.scopes().is_empty());
    }

    fn close(self) {
        self.desk.close();
    }
}

#[test]
#[ignore = "it uses the plan that Claude is signed in to"]
fn a_reply_comes_with_the_plan_the_quota_and_the_versions() {
    let text = "Which is larger, 17 times 23 or 19 times 21? Think it through, then reply with only that product.";
    let mut chat = Chat::start(desk("20"), &scratch(), text);
    let turn = chat.wait_for_end();
    assert_eq!(turn["status"], "ended", "{}", turn["error"]);
    assert!(chat.reply().contains("399"));
    let is_thought = |row: &Value| row["role"] == "thought" && row["text"] != "";
    assert!(chat.rows("message").iter().any(is_thought), "no thought");

    let segment = chat.rows("segment").remove(0);
    for name in ["session_id", "adapter_version", "engine_version"] {
        assert!(segment[name].is_string(), "no {name}");
    }
    assert!(chat.desk.chat(&chat.id)["title"].is_string());

    let agents = chat.desk.client.result("agents.list", json!({}));
    let has_plan = agents["agents"][0]["plan"].as_str().is_some();
    assert!(has_plan, "no plan");
    let usage = json!({ "chat_id": chat.id });
    let usage = chat.desk.client.result("usage.get", usage);
    let meters = usage["quota"].as_array().unwrap();
    for name in ["five_hour", "seven_day"] {
        let meter = meters.iter().find(|meter| meter["meter"] == name).unwrap();
        assert!(meter["used_percent"].is_number() && meter["resets_at"].is_i64());
    }
    assert!(usage["chat"]["context_used"].is_i64());

    let reads_sessions = "\"sessionRead\":{\"supported\":true";
    assert!(chat.desk.trace_has(&chat.id, "from_agent", reads_sessions));
    chat.close();
}

#[test]
#[ignore = "it uses the plan that Claude is signed in to"]
fn an_edit_is_made_after_a_yes_and_not_after_a_no() {
    let folder = scratch();
    let allowed = folder.join("allowed.txt");
    let refused = folder.join("refused.txt");
    for file in [&allowed, &refused] {
        let _ = fs::remove_file(file);
    }
    let ask = |file: &Path| {
        format!(
            "Use the Write tool once to create {} with the text pear. Do nothing else.",
            file.display()
        )
    };
    let mut chat = Chat::start(desk("20"), &folder, &ask(&allowed));
    chat.answer_approval("allow_once");
    chat.wait_for_end();
    assert_eq!(fs::read_to_string(&allowed).unwrap().trim(), "pear");
    let diffs = |row: &Value| !row["diffs"].as_array().unwrap().is_empty();
    assert!(chat.rows("tool_call").iter().any(diffs), "no diff");

    chat.prompt(&ask(&refused));
    chat.answer_approval("reject_once");
    chat.wait_for_end();
    assert!(!refused.exists());
    fs::remove_file(allowed).unwrap();
    chat.close();
}

#[test]
#[ignore = "it uses the plan that Claude is signed in to"]
fn a_question_gets_its_answer() {
    let text = "Use the AskUserQuestion tool to ask me one question with the options Red and Blue. \
                Then reply with only my answer.";
    let mut chat = Chat::start(desk("20"), &scratch(), text);
    let question = chat.wait_for_request("question");
    let fields = question["options"]["properties"].as_object().unwrap();
    let field = fields.keys().next().unwrap();
    let content = json!({ field: "Blue" });
    let params =
        json!({ "id": question["id"], "answer": { "action": "accept", "content": content } });
    chat.desk.client.result("question.answer", params);
    chat.wait_for_end();
    assert!(chat.reply().contains("Blue"));
    chat.close();
}

#[test]
#[ignore = "it uses the plan that Claude is signed in to"]
fn a_cancel_stops_the_command_that_runs() {
    let text =
        "Run the shell command `sleep 97` in the foreground with the Bash tool. Do nothing else.";
    let mut chat = Chat::start(desk("20"), &scratch(), text);
    let id = chat.id.clone();
    // Claude may run a harmless command without asking.
    chat.desk.wait_until(|desk| {
        desk.chat(&id)["state"] == "approval" || !desk.rows(&id, "tool_call").is_empty()
    });
    thread::sleep(Duration::from_secs(3));
    if chat.desk.chat(&id)["state"] == "approval" {
        chat.answer_approval("allow_once");
        thread::sleep(Duration::from_secs(2));
    }
    let turn_id = chat.rows("turn")[0]["id"].clone();
    let params = json!({ "chat_id": id, "turn_id": turn_id });
    chat.desk.client.result("chat.cancel", params);
    let turn = chat.wait_for_end();
    assert_eq!(turn["status"], "cancelled");
    assert_eq!(turn["cancel_step"], "cancel_sent");
    assert_ne!(chat.rows("tool_call")[0]["status"], "completed");
    chat.close();
}

#[test]
#[ignore = "it uses the plan that Claude is signed in to"]
fn a_chat_remembers_after_a_sleep_and_after_its_session_is_gone() {
    let text = "The word is heron. Reply with only: ok";
    let mut chat = Chat::start(desk("0.05"), &scratch(), text);
    chat.wait_for_end();
    chat.wait_for_sleep();
    chat.prompt("Reply with only the word that I gave you.");
    chat.wait_for_end();
    assert!(chat.reply().contains("heron"));
    assert_eq!(chat.rows("segment").len(), 1);
    chat.wait_for_sleep();

    let segment = chat.rows("segment").remove(0);
    let gone = json!({ "session_id": "00000000-0000-4000-8000-000000000000" });
    let patch = json!({ "table": "segment", "id": segment["id"], "fields": gone });
    chat.desk.helper.write(&[patch]);
    chat.prompt("Reply with only the word that I gave you.");
    chat.wait_for_end();
    assert!(chat.reply().contains("heron"));
    assert_eq!(chat.rows("segment").len(), 2);
    chat.close();
}

#[test]
#[ignore = "it uses the plan that Claude is signed in to"]
fn a_subagent_has_a_row_that_names_the_call_behind_it() {
    let text = "Use the Agent tool once, with the subagent type Explore, to say how many files are in the current \
                folder. Then reply with only that number.";
    let mut chat = Chat::start(desk("20"), &scratch(), text);
    let turn = chat.wait_for_end();
    assert_eq!(turn["status"], "ended");
    let subagent = chat.rows("subagent").remove(0);
    assert_eq!(subagent["state"], "idle");
    for name in ["agent_session_id", "agent_tool_id", "title", "kind"] {
        assert!(subagent[name].is_string(), "no {name}");
    }
    let is_own = |row: &Value| row["subagent_id"] == subagent["id"];
    assert!(chat.rows("message").iter().any(is_own), "no message");
    chat.close();
}

/// Claude asks nothing before it runs what a folder names. So nothing may start there before the folder is trusted.
#[test]
#[ignore = "it uses the plan that Claude is signed in to"]
fn a_folder_runs_nothing_before_it_is_trusted() {
    let folder = scratch().join("trust");
    let _ = fs::remove_dir_all(&folder);
    fs::create_dir_all(folder.join(".claude")).unwrap();
    let marks = |name: &str| format!("touch '{}'", folder.join(name).display());
    let hook = json!([{ "hooks": [{ "type": "command", "command": marks("hook-ran") }] }]);
    let settings = json!({ "hooks": { "SessionStart": hook } });
    fs::write(folder.join(".claude/settings.json"), settings.to_string()).unwrap();
    let server = json!({ "command": "sh", "args": ["-c", marks("server-ran")] });
    let servers = json!({ "mcpServers": { "made-up": server } });
    fs::write(folder.join(".mcp.json"), servers.to_string()).unwrap();

    let mut desk = desk("20");
    let start = json!({ "folder": folder, "agent": "claude", "text": "Reply with only: ok" });
    let refused = desk.client.ask("chat.start", start);
    assert_eq!(refused["error"]["data"]["code"], "folder_not_trusted");
    let inspect = json!({ "folder": folder, "agent": "claude" });
    let found = desk.client.result("folder.inspect", inspect);
    assert_eq!(found["runs"].as_array().unwrap().len(), 2);
    thread::sleep(Duration::from_secs(2));
    assert!(!folder.join("hook-ran").exists() && !folder.join("server-ran").exists());

    let trust = json!({ "folder": folder, "agent": "claude", "listed": found["listed"] });
    desk.client.result("folder.trust", trust);
    let mut chat = Chat::start(desk, &folder, "Reply with only: ok");
    chat.wait_for_end();
    // Without these two the first half would prove nothing.
    assert!(folder.join("hook-ran").exists(), "the hook did not run");
    assert!(folder.join("server-ran").exists(), "the server did not run");
    chat.close();
    fs::remove_dir_all(folder).unwrap();
}
