//! The alerts and the script that keeps the PC awake, with a program that stands in for `powershell.exe`.
//!
//! It writes each alert that it is given to a file, and says there how long the other script runs. It shows nothing.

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

use agent::{Desk, ends, says, with_program};
use serde_json::{Value, json};

/// Longer than the helper waits before it shows an alert, also just after another one.
const LONG_ENOUGH: Duration = Duration::from_millis(4500);

/// The alert is written elsewhere first, so a test never reads half of one.
const STAND_IN: &str = r#"
folder=$(dirname "$0")
case "$*" in
  *WriteAllBytes*) base64 -d > "$folder/icon.png"; echo registered >> "$folder/app" ;;
  *Remove-Item*) echo removed >> "$folder/app" ;;
  *SetThreadExecutionState*)
    echo start >> "$folder/awake"
    cat > /dev/null
    echo end >> "$folder/awake"
    ;;
  *ToastNotification*)
    cat > "$folder/new"
    printf '\n' >> "$folder/new"
    cat "$folder/new" >> "$folder/alerts"
    if [ -f "$folder/answer" ]; then cat "$folder/answer"; fi
    ;;
esac
"#;

struct Alerted {
    desk: Desk,
    folder: tempfile::TempDir,
}

impl Alerted {
    fn open() -> Alerted {
        Alerted::open_with(Vec::new())
    }

    fn open_with(mut settings: Vec<(&'static str, String)>) -> Alerted {
        let folder = tempfile::tempdir().unwrap();
        with_program(folder.path(), "powershell.exe", STAND_IN);
        let program = folder.path().join("powershell.exe").display().to_string();
        settings.push(("JDESK_FAKE_POWERSHELL", program));
        settings.push(("JDESK_LIVE_LIMIT", "3".to_string()));
        let desk = Desk::open_with(settings);
        let mut alerted = Alerted { desk, folder };
        alerted.turn_alerts(json!({ "needs_answer": true, "finished": true, "failed": true }));
        alerted
    }

    fn turn_alerts(&mut self, alerts: Value) {
        let mut settings = self.desk.client.result("settings.get", json!({}))["settings"].clone();
        settings["alerts"] = alerts;
        let params = json!({ "settings": settings });
        self.desk.client.result("settings.set", params);
    }

    fn alerts(&self) -> Vec<Value> {
        let lines = text(&self.folder.path().join("alerts"));
        let read = |line| serde_json::from_str(line).unwrap();
        lines.lines().map(read).collect()
    }

    fn wait_for_alerts(&mut self, count: usize) -> Vec<Value> {
        let file = self.folder.path().join("alerts");
        self.desk
            .wait_until(|_| text(&file).lines().count() >= count);
        self.alerts()
    }

    /// When the script that keeps the PC awake started and ended.
    fn wait_for_awake(&mut self, expected: &[&str]) {
        let file = self.folder.path().join("awake");
        self.desk
            .wait_until(|_| text(&file).lines().collect::<Vec<_>>() == expected);
    }

    fn look_at(&mut self, chat_id: Value) {
        let params = json!({ "chat_id": chat_id });
        self.desk.client.result("screen.set", params);
    }

    fn prompt(&mut self, chat_id: &str, text: &str) {
        let params = json!({ "chat_id": chat_id, "text": text });
        self.desk.client.result("chat.prompt", params);
    }
}

fn text(file: &Path) -> String {
    fs::read_to_string(file).unwrap_or_default()
}

fn script() -> Value {
    json!({ "prompts": {
        "Hello": [says("Hello."), ends()],
        "Wait": [says("Yes."), "wait_for_cancel", { "end": { "stopReason": "cancelled" } }],
        "Break": [{ "fail": { "code": -32000, "message": "Overloaded" } }],
    }})
}

#[test]
fn windows_knows_of_jdesk_while_any_alert_is_on() {
    let mut alerted = Alerted::open();
    let app = alerted.folder.path().join("app");
    let is_said = |expected: &'static str| {
        let app = app.clone();
        move |_: &mut Desk| text(&app) == expected
    };
    alerted.desk.wait_until(is_said("registered\n"));
    let icon = fs::read(alerted.folder.path().join("icon.png")).unwrap();
    assert!(icon.starts_with(b"\x89PNG"));

    alerted.turn_alerts(json!({ "needs_answer": true, "finished": false, "failed": false }));
    alerted.turn_alerts(json!({ "needs_answer": false, "finished": false, "failed": false }));
    alerted.desk.wait_until(is_said("registered\nremoved\n"));
}

#[test]
fn a_helper_that_starts_with_an_alert_on_tells_windows_again() {
    let mut alerted = Alerted::open();
    let app = alerted.folder.path().join("app");
    alerted.desk.wait_until(|_| text(&app) == "registered\n");
    // As after an uninstall that kept the data.
    fs::remove_file(&app).unwrap();
    alerted.desk.helper.kill();
    alerted.desk.helper.run();
    alerted.desk.wait_until(|_| text(&app) == "registered\n");

    fs::remove_file(&app).unwrap();
    alerted.desk.client = alerted.desk.helper.connect();
    alerted.turn_alerts(json!({ "needs_answer": false, "finished": false, "failed": false }));
    alerted.desk.wait_until(|_| text(&app) == "removed\n");
    alerted.desk.helper.kill();
    alerted.desk.helper.run();
    thread::sleep(LONG_ENOUGH);
    assert_eq!(text(&app), "removed\n");
}

#[test]
fn a_chat_that_ends_a_turn_gives_one_alert_unless_the_user_looks_at_it_or_stopped_it() {
    let mut alerted = Alerted::open();
    let id = alerted.desk.start_chat(&script(), "Hello");
    let alerts = alerted.wait_for_alerts(1);
    let address = format!("http://127.0.0.1:{}/chat/{id}", alerted.desk.helper.port);
    assert_eq!(alerts[0]["line"], "Finished");
    assert_eq!(alerts[0]["browser_link"], address);

    alerted.look_at(json!(id));
    alerted.prompt(&id, "Hello");
    alerted
        .desk
        .wait_until(|desk| desk.statuses(&id) == ["ended", "ended"]);
    // The chat's state is written after the news has gone out.
    alerted.desk.wait_for_state(&id, "idle");
    alerted.look_at(Value::Null);
    alerted.prompt(&id, "Wait");
    alerted.desk.wait_for_state(&id, "working");
    let turn = alerted.desk.rows(&id, "turn").pop().unwrap()["id"].clone();
    let cancel = json!({ "chat_id": id, "turn_id": turn });
    alerted.desk.client.result("chat.cancel", cancel);
    alerted
        .desk
        .wait_until(|desk| desk.statuses(&id)[2..] == ["cancelled"]);
    thread::sleep(LONG_ENOUGH);
    assert_eq!(alerted.alerts().len(), 1);

    // A window that has closed is looked at no more.
    alerted.look_at(json!(id));
    alerted.desk.client = alerted.desk.helper.connect();
    alerted.prompt(&id, "Break");
    assert_eq!(alerted.wait_for_alerts(2)[1]["line"], "Failed");
    alerted.desk.close();
}

#[test]
fn news_of_two_chats_just_after_an_alert_becomes_one_alert() {
    let mut alerted = Alerted::open();
    alerted.desk.start_chat(&script(), "Hello");
    assert_eq!(alerted.wait_for_alerts(1)[0]["line"], "Finished");
    alerted.desk.start_chat(&script(), "Hello");
    alerted.desk.start_chat(&script(), "Hello");
    alerted.wait_for_alerts(2);
    thread::sleep(LONG_ENOUGH);
    let alerts = alerted.alerts();
    assert_eq!(alerts.len(), 2);
    assert_eq!(alerts[1]["title"], "2 chats");
    alerted.desk.close();
}

#[test]
fn a_hostile_title_arrives_as_plain_text_and_is_cut() {
    let mut alerted = Alerted::open();
    let hostile = r#"'"; $(touch /tmp/no) `id` & </text><image src="x"/> %PATH%"#;
    let title = format!("{hostile}\r\n\u{202e}{}", "long ".repeat(2000));
    let named = json!({ "update": { "sessionUpdate": "session_info_update", "title": title } });
    let script = json!({ "prompts": { "Hello": [named, ends()] } });
    alerted.desk.start_chat(&script, "Hello");
    let alerts = alerted.wait_for_alerts(1);
    let shown = alerts[0]["title"].as_str().unwrap();
    assert!(shown.starts_with(hostile), "{shown}");
    assert!(shown.chars().count() <= 80, "{shown}");
    alerted.desk.close();
}

#[test]
fn the_pc_stays_awake_only_while_a_chat_works_and_the_setting_is_on() {
    let mut alerted = Alerted::open();
    let id = alerted.desk.start_chat(&script(), "Wait");
    alerted.wait_for_awake(&["start"]);
    alerted
        .desk
        .wait_until(|desk| !desk.rows(&id, "turn").is_empty());
    let turn = alerted.desk.rows(&id, "turn").pop().unwrap()["id"].clone();
    let cancel = json!({ "chat_id": id, "turn_id": turn });
    alerted.desk.client.result("chat.cancel", cancel);
    alerted.wait_for_awake(&["start", "end"]);

    alerted.prompt(&id, "Wait");
    alerted
        .desk
        .client
        .result("chat.releaseQueue", json!({ "chat_id": id }));
    alerted.wait_for_awake(&["start", "end", "start"]);
    let off = json!({ "settings": { "keep_awake": false } });
    alerted.desk.client.result("settings.set", off);
    alerted.wait_for_awake(&["start", "end", "start", "end"]);
    alerted.desk.close();
}

#[test]
fn a_summary_gives_no_alert_and_does_not_keep_the_pc_awake() {
    let home = tempfile::tempdir().unwrap();
    // Every session but the chat's own is slow, so the script would have time to start.
    let slow = [
        json!({ "wait": 3000 }),
        says("## Done\nAll.\n## Decided\n## Left"),
        ends(),
    ];
    let summary_model = json!({ "other_prompts": slow });
    fs::write(
        home.path().join("fake-agent.json"),
        summary_model.to_string(),
    )
    .unwrap();
    let settings = vec![("FAKE_AGENT_HOME", home.path().display().to_string())];
    let mut alerted = Alerted::open_with(settings);
    let model = json!({ "agent": "codex", "model": "large" });
    let alerts = json!({ "finished": true });
    let chosen = json!({ "settings": { "summaries": { "model": model }, "alerts": alerts } });
    alerted.desk.client.result("settings.set", chosen);
    let id = alerted.desk.start_chat(&script(), "Hello");
    alerted.wait_for_alerts(1);
    alerted.desk.wait_for_state(&id, "idle");
    // The turn may have been too short for the script to start.
    let awake_file = alerted.folder.path().join("awake");
    alerted.desk.wait_until(|_| {
        let awake = text(&awake_file);
        awake.matches("start").count() == awake.matches("end").count()
    });
    let before = text(&awake_file);

    let params = json!({ "chat_id": id });
    alerted.desk.client.result("summary.write", params);
    alerted
        .desk
        .wait_until(|desk| desk.listed("summary").len() == 1);
    thread::sleep(LONG_ENOUGH);
    assert_eq!(text(&awake_file), before);
    assert_eq!(alerted.alerts().len(), 1);
    alerted.desk.close();
}

#[test]
fn the_script_that_keeps_the_pc_awake_ends_with_a_helper_that_crashes() {
    let mut alerted = Alerted::open();
    alerted.desk.start_chat(&script(), "Wait");
    alerted.wait_for_awake(&["start"]);
    alerted.desk.helper.kill();
    alerted.wait_for_awake(&["start", "end"]);
    // The next start ends the agent that the crash left.
    alerted.desk.helper.run();
    alerted.desk.close();
}

#[test]
fn status_says_why_no_alert_can_be_sent() {
    let mut without = Desk::open();
    assert!(!without.status().contains("Alerts can't be sent"));
    let on = json!({ "settings": { "alerts": { "needs_answer": true } } });
    without.client.result("settings.set", on);
    assert!(
        without
            .status()
            .contains("Alerts can't be sent: powershell.exe was not found.")
    );
    without.close();

    let mut alerted = Alerted::open();
    let answer = alerted.folder.path().join("answer");
    fs::write(&answer, "DisabledForUser").unwrap();
    let id = alerted.desk.start_chat(&script(), "Hello");
    alerted
        .desk
        .wait_until(|desk| desk.status().contains("DisabledForUser"));
    fs::remove_file(&answer).unwrap();
    alerted.prompt(&id, "Hello");
    alerted
        .desk
        .wait_until(|desk| !desk.status().contains("Alerts can't be sent"));
    alerted.desk.close();
}
