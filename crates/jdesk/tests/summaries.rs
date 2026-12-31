//! Summaries: how a chat is summed up beside itself, and what a new chat starts with.

// The lint allows `unwrap` in tests, but it can't tell that the helper functions here are test code.
#![allow(clippy::unwrap_used)]

#[path = "common/agent.rs"]
mod agent;
#[path = "common/browser.rs"]
mod browser;
mod common;

use std::fs;
use std::path::Path;
use std::process::Command;
use std::thread;
use std::time::Duration;

use agent::{Desk, ends, says};
use serde_json::{Value, json};

const SUMMARY: &str = "## Done\nTwelve jars. JAR_TOKEN=abc is set.\n## Decided\n## Left\n";
const HIDDEN_SUMMARY: &str =
    "## Done\nTwelve jars. JAR_TOKEN=[secret hidden] is set.\n## Decided\n## Left";

/// What the agent of a chat does.
fn script() -> Value {
    let call = |id: &str, title: &str, status: &str| {
        json!({ "update": {
            "sessionUpdate": "tool_call", "toolCallId": id, "title": title, "status": status, "rawOutput": "a-long-output",
        }})
    };
    json!({ "forgets_sessions": true, "prompts": {
        "Count": [call("t-1", "Look", "completed"), call("t-2", "Weigh", "failed"), says("Twelve. JAR_TOKEN=abc is set."), ends()],
        "Label": [says("Labelled."), ends()],
        "Wait": ["wait_for_cancel", ends()],
    }})
}

/// Opens a helper whose summary model does this for each prompt. A session of a chat has a script of its own.
fn open(home: &Path, steps: &Value, settings: Vec<(&'static str, String)>) -> Desk {
    let script = json!({ "other_prompts": steps });
    fs::write(home.join("fake-agent.json"), script.to_string()).unwrap();
    let mut settings = settings;
    settings.push(("FAKE_AGENT_HOME", home.display().to_string()));
    let mut desk = Desk::open_with(settings);
    set(&mut desk, json!({}));
    desk
}

fn set(desk: &mut Desk, changed: Value) {
    let mut summaries = json!({ "model": { "agent": "codex", "model": "large" } });
    summaries
        .as_object_mut()
        .unwrap()
        .extend(changed.as_object().unwrap().clone());
    let settings = json!({ "settings": { "summaries": summaries } });
    desk.client.result("settings.set", settings);
}

fn code(reply: &Value) -> &str {
    reply["error"]["data"]["code"].as_str().unwrap_or("none")
}

/// What the summary model was sent, one for each prompt.
fn asked(home: &Path) -> Vec<Value> {
    let text = fs::read_to_string(home.join("asked.txt")).unwrap_or_default();
    let asked = text
        .lines()
        .map(|line| serde_json::from_str::<Value>(line).unwrap());
    // The prompts of the chats themselves are in the file too.
    asked
        .filter(|asked| {
            asked["prompt"][0]["text"]
                .as_str()
                .unwrap()
                .starts_with("Below ")
        })
        .collect()
}

/// Has a chat summed up, and gives the summary's row.
fn write_summary(desk: &mut Desk, id: &str) -> Value {
    let before = desk.listed("summary");
    desk.client
        .result("summary.write", json!({ "chat_id": id }));
    desk.wait_until(|desk| desk.listed("summary") != before);
    wait_for_work(desk);
    let all = desk.listed("summary");
    all.into_iter().find(|row| row["chat_id"] == id).unwrap()
}

fn work(desk: &mut Desk) -> Value {
    desk.client.result("summary.work", json!({}))
}

fn wait_for_work(desk: &mut Desk) {
    desk.wait_until(|desk| work(desk)["chats"] == json!([]));
}

fn prompt(desk: &mut Desk, id: &str, text: &str) {
    let params = json!({ "chat_id": id, "text": text });
    desk.client.result("chat.prompt", params);
}

#[test]
fn a_chat_that_sleeps_and_is_archived_is_summed_up_from_its_record_and_gets_no_turn() {
    let home = tempfile::tempdir().unwrap();
    let mut desk = open(
        home.path(),
        &json!([says("I read it. "), says(SUMMARY), ends()]),
        Vec::new(),
    );
    let id = desk.start_chat(&script(), "Count");
    desk.wait_for_state(&id, "idle");
    let archive = json!({ "chat_id": id, "archived": true });
    desk.client.result("chat.archive", archive);
    desk.wait_until(|desk| desk.scopes().is_empty());

    let summary = write_summary(&mut desk, &id);
    assert_eq!(summary["raw"], HIDDEN_SUMMARY);
    assert_eq!(
        [&summary["agent"], &summary["model"], &summary["parts"]],
        [&json!("codex"), &json!("large"), &json!(1)]
    );
    assert_eq!(desk.statuses(&id), ["ended"]);
    assert_eq!(desk.rows(&id, "segment").len(), 1);
    assert_eq!(desk.scopes(), Vec::<String>::new());

    let [asked] = asked(home.path()).try_into().unwrap();
    let text = asked["prompt"][0]["text"].as_str().unwrap();
    let chat = "User:\nCount\n\nTool: Look\n\nTool: Weigh (failed)\n\nAgent:\nTwelve. JAR_TOKEN=[secret hidden] is set.\n";
    assert!(text.contains(chat), "{text}");
    assert!(!text.contains("a-long-output"));
    assert_eq!(asked["chosen"]["model"], "large");
    assert_eq!(asked["chosen"]["mode"], "read-only");
    assert_eq!(asked["meta"], json!({ "codex": { "ephemeral": true } }));

    // Later turns come after the whole of what was read before, and the old summary is not among it.
    desk.client
        .result("chat.archive", json!({ "chat_id": id, "archived": false }));
    prompt(&mut desk, &id, "Label");
    desk.wait_until(|desk| desk.statuses(&id) == ["ended", "ended"]);
    let newer = write_summary(&mut desk, &id);
    assert_ne!(newer["id"], summary["id"]);
    let text = asked_text(home.path(), 1);
    assert!(text.contains(chat) && text.contains("User:\nLabel\n\nAgent:\nLabelled."));
    assert!(!text.contains("Twelve jars"));
    desk.close();
}

fn asked_text(home: &Path, index: usize) -> String {
    let asked = asked(home);
    asked[index]["prompt"][0]["text"]
        .as_str()
        .unwrap()
        .to_string()
}

#[test]
fn a_long_chat_is_read_in_parts_and_the_summary_tells_how_many() {
    let home = tempfile::tempdir().unwrap();
    let mut desk = open(home.path(), &json!([says(SUMMARY), ends()]), Vec::new());
    let long = "jar ".repeat(50 * 1024);
    let script =
        json!({ "prompts": { "Count": [says(&long), ends()], "Again": [says(&long), ends()] } });
    let id = desk.start_chat(&script, "Count");
    desk.wait_for_state(&id, "idle");
    prompt(&mut desk, &id, "Again");
    desk.wait_until(|desk| desk.statuses(&id) == ["ended", "ended"]);
    let summary = write_summary(&mut desk, &id);
    assert_eq!(summary["parts"], 2);
    assert_eq!(asked(home.path()).len(), 3);
    assert!(asked_text(home.path(), 1).contains("part 2 of 2"));
    let joined = asked_text(home.path(), 2);
    assert_eq!(joined.matches("Twelve jars.").count(), 2);
    assert!(!joined.contains("jar jar"));
    desk.close();
}

#[test]
fn a_summary_that_was_not_written_says_why_until_the_next_try() {
    let home = tempfile::tempdir().unwrap();
    let stopped = json!([says("## Do"), { "end": { "stopReason": "max_tokens" } }]);
    let mut desk = open(home.path(), &stopped, Vec::new());
    let id = desk.start_chat(&script(), "Count");
    desk.wait_for_state(&id, "idle");
    let write = json!({ "chat_id": id });
    desk.client.result("summary.write", write.clone());
    wait_for_work(&mut desk);
    let failed = work(&mut desk)["failed"].clone();
    assert_eq!(failed[0]["chat_id"], id);
    assert!(failed[0]["reason"].as_str().unwrap().contains("max_tokens"));
    assert_eq!(desk.listed("summary"), Vec::<Value>::new());

    let works = json!({ "other_prompts": [says(SUMMARY), ends()] });
    fs::write(home.path().join("fake-agent.json"), works.to_string()).unwrap();
    write_summary(&mut desk, &id);
    assert_eq!(work(&mut desk)["failed"], json!([]));

    let silent = desk.start_chat(&json!({ "exit_at_start": 3 }), "Count");
    desk.wait_for_chat(&silent, |chat| !chat["last_error"].is_null());
    let refused = desk
        .client
        .ask("summary.write", json!({ "chat_id": silent }));
    assert_eq!(code(&refused), "nothing_said");
    let refused = desk
        .client
        .ask("summary.write", json!({ "chat_id": "none" }));
    assert_eq!(code(&refused), "unknown_chat");
    desk.close();
}

#[test]
fn with_automatic_on_a_chat_is_summed_up_once_when_it_goes_to_sleep() {
    let home = tempfile::tempdir().unwrap();
    let soon = vec![("JDESK_IDLE_MINUTES", "0.02".to_string())];
    let mut desk = open(home.path(), &json!([says(SUMMARY), ends()]), soon);
    let id = desk.start_chat(&script(), "Count");
    desk.wait_until(|desk| desk.statuses(&id) == ["ended"] && desk.scopes().is_empty());
    thread::sleep(Duration::from_millis(500));
    assert_eq!(asked(home.path()).len(), 0);

    set(&mut desk, json!({ "is_automatic": true }));
    prompt(&mut desk, &id, "Label");
    desk.wait_until(|desk| desk.listed("summary").len() == 1);
    wait_for_work(&mut desk);
    // It wakes for a new model and sleeps again, with no turn since.
    let model = json!({ "chat_id": id, "option": "model", "value": "large" });
    desk.client.result("chat.setOption", model);
    prompt(&mut desk, &id, "Wait");
    desk.wait_until(|desk| desk.statuses(&id).last().unwrap() == "running");
    assert_eq!(asked(home.path()).len(), 1);
    let turn_id = desk.rows(&id, "turn").last().unwrap()["id"].clone();
    desk.client
        .result("chat.cancel", json!({ "chat_id": id, "turn_id": turn_id }));
    desk.wait_until(|_| asked(home.path()).len() == 2);
    wait_for_work(&mut desk);

    desk.client
        .result("chat.archive", json!({ "chat_id": id, "archived": true }));
    thread::sleep(Duration::from_millis(500));
    assert_eq!(asked(home.path()).len(), 2);
    desk.close();
}

/// Makes a repo and a chat in it, and gives the IDs of the chat and of its project.
fn chat_in_repo(desk: &mut Desk, name: &str, text: &str) -> (String, String) {
    let folder = desk.folder(name, &script());
    let mut make_repo = Command::new("git");
    make_repo.args(["init", "--quiet"]).arg(&folder);
    assert!(make_repo.status().unwrap().success());
    let params = json!({ "folder": folder, "agent": "claude", "text": text });
    let started = desk.client.result("chat.start", params);
    let id = started["chat_id"].as_str().unwrap().to_string();
    let chat = desk.wait_for_state(&id, "idle");
    (id, chat["project_id"].as_str().unwrap().to_string())
}

fn of_project(desk: &mut Desk, project: &str) -> Value {
    let params = json!({ "project_id": project });
    desk.client.result("project.summary", params)
}

fn update_project(desk: &mut Desk, project: &str) -> Value {
    let params = json!({ "project_id": project });
    desk.client.result("project.updateSummary", params);
    desk.wait_until(|desk| of_project(desk, project)["asked_at"].is_null());
    of_project(desk, project)
}

fn cost(desk: &mut Desk, project: &str) -> Value {
    let params = json!({ "project_id": project });
    desk.client.result("project.updateCost", params)
}

const PLAN: &str = "## Done\nTwelve jars.\n## Decided\n- One shelf. JAR_TOKEN=abc\n## Left\nNone.";

#[test]
fn a_projects_summary_keeps_what_each_chat_decided_and_shortens_only_what_was_done() {
    let home = tempfile::tempdir().unwrap();
    let mut desk = open(home.path(), &json!([says(PLAN), ends()]), Vec::new());
    let (first, project) = chat_in_repo(&mut desk, "jars", "Count");
    let nothing =
        json!({ "summary": null, "uncovered_chats": 1, "asked_at": null, "problem": null });
    assert_eq!(of_project(&mut desk, &project), nothing);
    assert_eq!(cost(&mut desk, &project), json!({ "chats": 1, "turns": 1 }));

    // What was done in one chat alone needs no prompt of its own.
    let one = update_project(&mut desk, &project);
    assert_eq!(asked(home.path()).len(), 1);
    assert_eq!(one["summary"]["done"], "Twelve jars.");
    assert_eq!(one["uncovered_chats"], 0);
    assert_eq!(cost(&mut desk, &project), json!({ "chats": 0, "turns": 0 }));

    let (second, _) = chat_in_repo(&mut desk, "jars", "Label");
    assert_eq!(of_project(&mut desk, &project)["uncovered_chats"], 1);
    assert_eq!(cost(&mut desk, &project), json!({ "chats": 1, "turns": 2 }));
    let both = update_project(&mut desk, &project)["summary"].clone();
    let chats = both["chats"].as_array().unwrap();
    let of_each: Vec<[&Value; 3]> = chats
        .iter()
        .map(|chat| [&chat["chat_id"], &chat["decided"], &chat["left"]])
        .collect();
    let decided = json!("- One shelf. JAR_TOKEN=[secret hidden]");
    assert_eq!(
        of_each,
        [
            [&json!(second), &decided, &json!("")],
            [&json!(first), &decided, &json!("")]
        ]
    );
    let prompt = asked_text(home.path(), 2);
    assert_eq!(prompt.matches("Twelve jars.").count(), 2);
    assert!(!prompt.contains("One shelf"));

    // It has the words of a chat, so it goes with the chat.
    desk.client
        .result("chat.delete", json!({ "chat_id": first }));
    let left = of_project(&mut desk, &project);
    assert_eq!(
        [&left["summary"], &left["uncovered_chats"]],
        [&Value::Null, &json!(1)]
    );
    desk.close();
}

#[test]
fn a_project_is_summed_up_by_itself_only_with_automatic_on_and_once_for_the_same_summaries() {
    let home = tempfile::tempdir().unwrap();
    let mut desk = open(home.path(), &json!([says(PLAN), ends()]), Vec::new());
    let (first, project) = chat_in_repo(&mut desk, "jars", "Count");
    let (second, _) = chat_in_repo(&mut desk, "jars", "Label");
    write_summary(&mut desk, &first);
    write_summary(&mut desk, &second);
    assert!(of_project(&mut desk, &project)["asked_at"].is_null());
    assert_eq!(asked(home.path()).len(), 2);

    let fails = json!({ "other_prompts": [{ "end": { "stopReason": "refusal" } }] });
    fs::write(home.path().join("fake-agent.json"), fails.to_string()).unwrap();
    set(&mut desk, json!({ "is_automatic": true }));
    assert!(of_project(&mut desk, &project)["asked_at"].is_number());
    desk.wait_until(|desk| of_project(desk, &project)["asked_at"].is_null());
    let failed = of_project(&mut desk, &project);
    assert!(failed["problem"].as_str().unwrap().contains("refusal"));
    assert_eq!(asked(home.path()).len(), 3);
    desk.close();
}

#[test]
fn a_new_chat_sends_the_projects_summary_in_front_of_its_first_prompt() {
    let home = tempfile::tempdir().unwrap();
    let mut desk = open(home.path(), &json!([says(PLAN), ends()]), Vec::new());
    let (id, project) = chat_in_repo(&mut desk, "jars", "Label");
    desk.client
        .result("chat.rename", json!({ "chat_id": id, "title": "Jars" }));
    let summary = update_project(&mut desk, &project)["summary"].clone();

    // The agent does not start, and the helper stops before the prompt goes out.
    let folder = desk.folder("later", &json!({ "exit_at_start": 3 }));
    let start = json!({
        "folder": folder, "agent": "antigravity", "text": "Label", "summary_id": summary["id"],
        "prompt_id": "0f3c2a51-7b6e-4d5a-9a43-2f1b0c9d8e7f",
    });
    let started = desk.client.result("chat.start", start.clone());
    let later = started["chat_id"].as_str().unwrap().to_string();
    desk.wait_for_chat(&later, |chat| !chat["last_error"].is_null());
    desk.helper.restart();
    desk.client = desk.helper.connect();
    let mut works = script();
    works["forgets_sessions"] = json!(false);
    fs::write(folder.join("fake-agent.json"), works.to_string()).unwrap();
    desk.client
        .result("chat.releaseQueue", json!({ "chat_id": later }));
    desk.wait_until(|desk| desk.statuses(&later) == ["ended"]);

    let messages = desk.messages(&later);
    let sent = "## Done\nTwelve jars.\n\n## Decided\nFrom \"Jars\":\n- One shelf. JAR_TOKEN=[secret hidden]\n\n(End";
    assert!(
        messages[0].starts_with("handover: ") && messages[0].contains(sent),
        "{}",
        messages[0]
    );
    assert_eq!(messages[1..], ["user: Label", "agent: Labelled."]);
    assert_eq!(desk.rows(&later, "segment")[0]["handover_pending"], false);
    // It is sent once.
    prompt(&mut desk, &later, "Label");
    desk.wait_until(|desk| desk.statuses(&later) == ["ended", "ended"]);
    let handovers = desk.messages(&later);
    let handovers = handovers.iter().filter(|line| line.starts_with("handover"));
    assert_eq!(handovers.count(), 1);

    assert_eq!(
        desk.client.result("chat.start", start.clone())["chat_id"],
        later
    );
    let mut unknown = start;
    unknown["summary_id"] = json!("none");
    unknown["prompt_id"] = Value::Null;
    let refused = desk.client.ask("chat.start", unknown);
    assert_eq!(code(&refused), "bad_params");
    desk.close();
}

#[test]
fn with_summaries_off_none_is_written_or_sent_and_the_old_ones_stay() {
    let home = tempfile::tempdir().unwrap();
    let mut desk = open(home.path(), &json!([says(SUMMARY), ends()]), Vec::new());
    let id = desk.start_chat(&script(), "Count");
    desk.wait_for_state(&id, "idle");
    let summary = write_summary(&mut desk, &id);
    let to = json!({ "chat_id": id, "agent": "codex" });
    let text = |desk: &mut Desk| {
        let preview = desk.client.result("chat.previewHandover", to.clone());
        preview["text"].as_str().unwrap().to_string()
    };
    assert!(text(&mut desk).contains("## Done"));

    set(&mut desk, json!({ "is_on": false, "is_automatic": true }));
    assert!(!text(&mut desk).contains("## Done"));
    let refused = desk.client.ask("summary.write", json!({ "chat_id": id }));
    assert_eq!(code(&refused), "summaries_off");
    prompt(&mut desk, &id, "Label");
    desk.wait_until(|desk| desk.statuses(&id) == ["ended", "ended"]);
    desk.wait_for_state(&id, "idle");
    desk.client
        .result("chat.archive", json!({ "chat_id": id, "archived": true }));
    thread::sleep(Duration::from_millis(500));
    assert_eq!(asked(home.path()).len(), 1);
    set(&mut desk, json!({}));
    assert_eq!(desk.listed("summary"), [summary]);
    desk.close();
}
