//! Subagents that a chat starts in other agents, through jdesk's own MCP server.

// The lint allows `unwrap` in tests, but it can't tell that the helper functions here are test code.
#![allow(clippy::unwrap_used)]

#[path = "common/agent.rs"]
mod agent;
#[path = "common/browser.rs"]
mod browser;
mod common;

use std::fs;
use std::path::Path;

use agent::{Desk, ends, says};
use serde_json::{Value, json};

fn starts(agent: &str, prompt: &str) -> Value {
    json!({ "call_tool": {
        "tool": "start_subagent",
        "arguments": { "agent": agent, "title": format!("{prompt} title"), "prompt": prompt },
    }})
}

fn waits_for(ids: &[&str]) -> Value {
    json!({ "call_tool": { "tool": "wait_for_subagents", "arguments": { "ids": ids } } })
}

fn desk(home: &Path, limit: &str) -> Desk {
    Desk::open_with(vec![
        ("FAKE_AGENT_HOME", home.display().to_string()),
        ("JDESK_LIVE_LIMIT", limit.to_string()),
    ])
}

/// The chats that a chat started, oldest first.
/// The chats that this one started, oldest first. Their times can be in another order, when the PC's clock is put back.
fn children(desk: &mut Desk, parent: &str) -> Vec<Value> {
    let chats = desk.listed("chat");
    let database = desk.database();
    let mut query = database
        .prepare("select id from chat where parent_chat_id = ?1 order by rowid")
        .unwrap();
    let ids = query
        .query_map([parent], |row| row.get::<_, String>(0))
        .unwrap();
    ids.filter_map(|id| {
        let id = id.unwrap();
        chats.iter().find(|chat| chat["id"] == id).cloned()
    })
    .collect()
}

fn child_statuses(desk: &mut Desk, parent: &str) -> Vec<String> {
    let status = |chat: &Value| chat["child"]["status"].as_str().unwrap().to_string();
    children(desk, parent).iter().map(status).collect()
}

fn wait_for_children(desk: &mut Desk, parent: &str, expected: &[&str]) {
    let parent = parent.to_string();
    desk.wait_until(|desk| child_statuses(desk, &parent) == expected);
}

/// What the parent said last, which is what its last call gave.
fn last_answer(desk: &mut Desk, id: &str) -> String {
    desk.messages(id).pop().unwrap()
}

/// The servers of each session that a chat opened in this folder, oldest first.
fn handed(home: &Path) -> Vec<Vec<Value>> {
    let text = fs::read_to_string(home.join("servers.txt")).unwrap();
    text.lines()
        .map(|line| serde_json::from_str::<Value>(line).unwrap())
        .filter(|session| !session["folder"].as_str().unwrap().contains("/empty/"))
        .map(|session| session["servers"].as_array().unwrap().clone())
        .collect()
}

/// The value of the header that a chat's agent calls the server with.
fn authorization(home: &Path) -> String {
    let servers = handed(home).remove(0);
    let value = &servers[0]["headers"][0]["value"];
    value.as_str().unwrap().to_string()
}

fn cancel(desk: &mut Desk, id: &str) {
    let turn = desk.rows(id, "turn").pop().unwrap();
    let params = json!({ "chat_id": id, "turn_id": turn["id"] });
    desk.client.result("chat.cancel", params);
}

fn files_with(folder: &Path, text: &str) -> Vec<String> {
    let mut found = Vec::new();
    for entry in fs::read_dir(folder).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            found.extend(files_with(&path, text));
            continue;
        }
        // The socket can't be read.
        let mut bytes = fs::read(&path).unwrap_or_default();
        if path.extension().is_some_and(|extension| extension == "zst") {
            bytes = zstd::decode_all(bytes.as_slice()).unwrap();
        }
        if bytes.windows(text.len()).any(|one| one == text.as_bytes()) {
            found.push(path.display().to_string());
        }
    }
    found
}

#[test]
fn two_subagents_run_at_once_and_their_answers_come_back() {
    let home = tempfile::tempdir().unwrap();
    let mut desk = desk(home.path(), "3");
    let script = json!({ "prompts": {
        "Ask both": [starts("codex", "Codex part"), starts("antigravity", "Antigravity part"), waits_for(&["$1", "$2"]), ends()],
        "Codex part": [says("Forty jars."), { "wait": 1500 }, ends()],
        "Antigravity part": [says("Two are empty."), { "wait": 1500 }, ends()],
    }});
    let id = desk.start_chat(&script, "Ask both");
    let both_work = |desk: &mut Desk| {
        let children = children(desk, &id);
        children.len() == 2
            && children
                .iter()
                .all(|child| !child["turn_started_at"].is_null())
    };
    desk.wait_until(both_work);
    desk.wait_for_state(&id, "idle");

    let answer = last_answer(&mut desk, &id);
    assert!(answer.contains("Codex part title (Codex, "), "{answer}");
    assert!(answer.contains("Forty jars.") && answer.contains("Two are empty."));
    let parent = desk.chat(&id);
    let turn = desk.rows(&id, "turn").pop().unwrap();
    let children = children(&mut desk, &id);
    let agents: Vec<&Value> = children.iter().map(|child| &child["agent"]).collect();
    assert_eq!(agents, ["codex", "antigravity"]);
    for child in &children {
        assert_eq!(child["parent_turn_id"], turn["id"]);
        assert_eq!(child["folder"], parent["folder"]);
        assert_eq!(child["child"]["status"], "ended");
    }
    // They have a mode that asks first, and they sleep as soon as they are done.
    assert_eq!(
        (&children[0]["mode"], &children[1]["mode"]),
        (&json!("read-only"), &json!("default"))
    );
    desk.wait_until(|desk| desk.scopes().len() == 1);

    // Only the parent has the server, and its token is in no file of the helper.
    let handed = handed(home.path());
    assert_eq!(
        handed.iter().map(Vec::len).collect::<Vec<usize>>(),
        [1, 0, 0]
    );
    let authorization = authorization(home.path());
    let token = authorization.strip_prefix("Bearer ").unwrap();
    assert_eq!(files_with(&desk.helper.data(), token), Vec::<String>::new());
    desk.close();
}

#[test]
fn only_the_agent_of_a_running_chat_gets_an_answer() {
    let home = tempfile::tempdir().unwrap();
    let mut desk = desk(home.path(), "3");
    let script = json!({ "prompts": { "Wait": ["wait_for_cancel", { "end": { "stopReason": "cancelled" } }] } });
    let id = desk.start_chat(&script, "Wait");
    desk.wait_until(|desk| desk.statuses(&id) == ["running"]);
    let authorization = authorization(home.path());

    let body = json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/list" }).to_string();
    let port = common::port(&desk.helper.data());
    let status = |headers: &[(&str, &str)]| {
        browser::send(port, "POST", "/mcp", headers, Some(body.as_bytes())).status
    };
    let good = ("Authorization", authorization.as_str());
    let own_origin = desk.helper.origin();
    assert_eq!(status(&[good]), 200);
    assert_eq!(status(&[]), 401);
    assert_eq!(status(&[("Authorization", "Bearer made-up")]), 401);
    assert_eq!(status(&[good, ("Host", "localhost:4820")]), 403);
    assert_eq!(status(&[good, ("Origin", "http://127.0.0.1:3000")]), 403);
    assert_eq!(status(&[good, ("Sec-Fetch-Site", "cross-site")]), 403);
    // The sign-in of a browser opens nothing here.
    let sign_in = desk.helper.sign_in();
    assert_eq!(
        status(&[("Cookie", &sign_in.cookie), ("Origin", &own_origin)]),
        401
    );

    // The token ends with the agent.
    cancel(&mut desk, &id);
    desk.wait_for_state(&id, "idle");
    desk.client
        .result("chat.archive", json!({ "chat_id": id, "archived": true }));
    assert_eq!(status(&[good]), 401);
    desk.close();
}

#[test]
fn chats_that_fill_every_place_still_get_their_subagents_done() {
    let home = tempfile::tempdir().unwrap();
    let mut desk = desk(home.path(), "2");
    let script = json!({ "prompts": {
        "Ask twice": [starts("codex", "First part"), starts("codex", "Second part"), { "wait": 300 }, waits_for(&["$1", "$2"]), ends()],
        "First part": [{ "wait": 1200 }, says("One."), ends()],
        "Second part": [{ "wait": 1200 }, says("Two."), ends()],
    }});
    let ids = [
        desk.start_chat(&script, "Ask twice"),
        desk.start_chat(&script, "Ask twice"),
    ];
    // Each has a subagent at work in its own place, and the other one waits.
    desk.wait_until(|desk| {
        ids.iter().all(|id| {
            let children = children(desk, id);
            children
                .iter()
                .filter(|child| child["queue_held_reason"] == "no_place")
                .count()
                == 1
                && children
                    .iter()
                    .filter(|child| !child["turn_started_at"].is_null())
                    .count()
                    == 1
        })
    });
    for id in &ids {
        desk.wait_for_state(id, "idle");
        let answer = last_answer(&mut desk, id);
        assert!(
            answer.contains("One.") && answer.contains("Two."),
            "{answer}"
        );
    }
    desk.close();
}

#[test]
fn a_child_start_checks_again_when_its_model_is_missing_from_the_saved_offer() {
    let home = tempfile::Builder::new().suffix("_test").tempdir().unwrap();
    let path = home.path().join("fake-agent.json");
    fs::write(&path, json!({ "commands": [] }).to_string()).unwrap();
    let mut desk = desk(home.path(), "3");
    desk.client
        .result("agents.check", json!({ "agent": "codex" }));

    fs::write(
        &path,
        json!({ "commands": [], "extra_model": "wide" }).to_string(),
    )
    .unwrap();
    let script = json!({ "extra_model": "wide", "prompts": {
        "Ask": [
            { "call_tool": { "tool": "start_subagent", "arguments": {
                "agent": "codex", "model": "wide", "title": "The water", "prompt": "Take a sample."
            } } },
            waits_for(&["$1"]),
            ends()
        ],
        "Take a sample.": [says("I took one."), ends()]
    } });
    let parent = desk.start_chat(&script, "Ask");
    desk.wait_until(|desk| desk.statuses(&parent) == ["ended"]);
    let children = children(&mut desk, &parent);
    assert_eq!(children.len(), 1);
    assert_eq!(children[0]["model"], "wide");
    assert!(last_answer(&mut desk, &parent).contains("I took one."));
    desk.close();
}

#[test]
fn a_turn_starts_four_at_most_and_a_subagent_starts_none() {
    let home = tempfile::tempdir().unwrap();
    let mut desk = desk(home.path(), "20");
    let again = starts("codex", "Try it yourself");
    let script = json!({ "prompts": {
        "Ask too often": [again, again, again, again, again, waits_for(&["$1", "$2", "$3", "$4"]), ends()],
        "Try it yourself": [again, ends()],
        "Ask badly": [
            starts("claude", "Of my own kind"),
            { "call_tool": { "tool": "start_subagent", "arguments": { "agent": "codex", "model": "huge", "title": "t", "prompt": "p" } } },
            waits_for(&["somebody-else"]),
            ends(),
        ],
    }});
    let id = desk.start_chat(&script, "Ask too often");
    desk.wait_for_state(&id, "idle");
    assert_eq!(children(&mut desk, &id).len(), 4);
    let said = desk.messages(&id);
    assert!(said[5].contains("can't start more"), "{said:?}");
    // The fake agent says it when the server is not there.
    assert_eq!(
        said[6].matches("there is no server jdesk").count(),
        4,
        "{said:?}"
    );

    desk.client
        .result("chat.prompt", json!({ "chat_id": id, "text": "Ask badly" }));
    desk.wait_until(|desk| desk.statuses(&id).len() == 2);
    desk.wait_for_state(&id, "idle");
    let said = desk.messages(&id).split_off(8);
    assert!(said[0].contains("your own tools"), "{said:?}");
    assert!(said[1].contains("small, large, tiny"), "{said:?}");
    assert!(said[2].contains("no subagent with the ID"), "{said:?}");
    assert_eq!(children(&mut desk, &id).len(), 4);
    desk.close();
}

#[test]
fn a_cancel_of_the_turn_ends_the_subagents_that_work_and_the_ones_that_wait() {
    let home = tempfile::tempdir().unwrap();
    let mut desk = desk(home.path(), "1");
    let cancelled = json!({ "end": { "stopReason": "cancelled" } });
    let script = json!({ "prompts": {
        "Ask": [starts("codex", "Quick part"), waits_for(&["$1"]), starts("codex", "Part"), starts("codex", "Part"), "wait_for_cancel", cancelled],
        "Quick part": [says("Done."), ends()],
        "Part": ["wait_for_cancel", cancelled],
    }});
    let id = desk.start_chat(&script, "Ask");
    desk.wait_until(|desk| {
        let children = children(desk, &id);
        children.len() == 3
            && !children[1]["turn_started_at"].is_null()
            && children[2]["queue_held_reason"] == "no_place"
    });
    cancel(&mut desk, &id);
    wait_for_children(&mut desk, &id, &["ended", "cancelled", "cancelled"]);
    desk.wait_for_state(&id, "idle");
    desk.wait_until(|desk| desk.scopes().len() == 1);
    let third = children(&mut desk, &id).pop().unwrap();
    assert_eq!(
        desk.statuses(third["id"].as_str().unwrap()),
        Vec::<String>::new()
    );
    desk.close();
}

#[test]
fn a_subagent_asks_in_its_parent_and_the_parent_reads_how_it_ended() {
    let home = tempfile::tempdir().unwrap();
    let mut desk = desk(home.path(), "3");
    let options = json!([{ "optionId": "yes", "name": "Yes", "kind": "allow_once" }]);
    let asks = json!({ "ask": { "method": "session/request_permission", "params": {
        "toolCall": { "toolCallId": "ring", "title": "Ring the bell", "kind": "execute" }, "options": options,
    }}});
    let script = json!({ "prompts": {
        "Ask": [starts("codex", "Ring"), starts("codex", "Break"), starts("codex", "Hang"), waits_for(&["$1", "$2", "$3"]), ends()],
        "Ring": [asks, ends()],
        "Break": [{ "fail": { "code": -32603, "message": "You have hit your limit." } }],
        "Hang": ["wait_for_cancel", { "end": { "stopReason": "cancelled" } }],
    }});
    let id = desk.start_chat(&script, "Ask");
    desk.wait_for_state(&id, "approval");
    let approval = desk.listed("approval").pop().unwrap();
    let asker = children(&mut desk, &id).remove(0);
    assert_eq!(approval["chat_id"], asker["id"]);
    desk.client.result(
        "approval.answer",
        json!({ "id": approval["id"], "option_id": "yes" }),
    );

    wait_for_children(&mut desk, &id, &["ended", "failed", "running"]);
    let hanging = children(&mut desk, &id).remove(2);
    let hanging = hanging["id"].as_str().unwrap().to_string();
    desk.wait_until(|desk| desk.statuses(&hanging) == ["running"]);
    cancel(&mut desk, &hanging);
    desk.wait_for_state(&id, "idle");
    let answer = last_answer(&mut desk, &id);
    assert!(answer.contains("optionId"), "{answer}");
    assert!(answer.contains("You have hit your limit."), "{answer}");
    assert!(answer.contains("The user stopped it."), "{answer}");
    desk.close();
}

#[test]
fn a_folder_that_the_agent_is_not_trusted_in_starts_no_subagent() {
    let home = tempfile::tempdir().unwrap();
    let mut desk = desk(home.path(), "3");
    let script = json!({ "prompts": { "Ask": [starts("codex", "Part"), ends()] } });
    let folder = desk.folder("work", &script);
    fs::create_dir(folder.join(".codex")).unwrap();
    fs::write(
        folder.join(".codex/config.toml"),
        "[mcp_servers.tides]\ncommand = \"tide-server\"\n",
    )
    .unwrap();
    let params = json!({ "folder": folder, "agent": "claude", "text": "Ask" });
    let started = desk.client.result("chat.start", params);
    let id = started["chat_id"].as_str().unwrap().to_string();
    desk.wait_until(|desk| desk.statuses(&id) == ["ended"]);
    let answer = last_answer(&mut desk, &id);
    assert!(answer.contains("has not allowed"), "{answer}");
    assert_eq!(children(&mut desk, &id), Vec::<Value>::new());
    desk.close();
}

#[test]
fn a_helper_that_starts_again_marks_the_chat_and_its_subagents_as_cut_short() {
    let home = tempfile::tempdir().unwrap();
    let mut desk = desk(home.path(), "1");
    let script = json!({ "prompts": {
        "Ask": [starts("codex", "Part"), starts("codex", "Part"), waits_for(&["$1", "$2"]), ends()],
        "Part": ["wait_for_cancel", ends()],
    }});
    let id = desk.start_chat(&script, "Ask");
    desk.wait_until(|desk| {
        let children = children(desk, &id);
        children.len() == 2
            && !children[0]["turn_started_at"].is_null()
            && children[1]["queue_held_reason"] == "no_place"
    });
    desk.helper.kill();
    desk.helper.run();
    desk.client = desk.helper.connect();
    assert_eq!(desk.statuses(&id), ["cut_short"]);
    assert_eq!(child_statuses(&mut desk, &id), ["cut_short", "cut_short"]);
    desk.close_and_read_log();
}

#[test]
fn the_setting_takes_the_tools_away_also_from_a_chat_that_has_them() {
    let home = tempfile::tempdir().unwrap();
    let mut desk = desk(home.path(), "3");
    let script = json!({ "prompts": { "Hello": [says("Hello."), ends()], "Ask": [starts("codex", "Part"), ends()] } });
    let id = desk.start_chat(&script, "Hello");
    desk.wait_until(|desk| desk.statuses(&id) == ["ended"]);
    let settings = json!({ "settings": { "subagents_in_other_agents": false } });
    desk.client.result("settings.set", settings);
    desk.client
        .result("chat.prompt", json!({ "chat_id": id, "text": "Ask" }));
    desk.wait_until(|desk| desk.statuses(&id) == ["ended", "ended"]);
    assert!(last_answer(&mut desk, &id).contains("turned off"));

    let other = desk.start_chat(&script, "Hello");
    desk.wait_until(|desk| desk.statuses(&other) == ["ended"]);
    assert_eq!(handed(home.path()).last().unwrap(), &Vec::<Value>::new());
    desk.close();
}

/// Its files show in its own chat and among all artefacts, so it is told where to put them.
#[test]
fn a_subagent_knows_its_artefacts_folder_and_its_files_show() {
    let home = tempfile::tempdir().unwrap();
    let mut desk = desk(home.path(), "3");
    let script = json!({ "prompts": {
        "Ask": [starts("codex", "Draw it"), waits_for(&["$1"]), ends()],
        "Draw it": [{ "write_artefact": { "path": "bell.md", "text": "# The bell" } }, says("Drawn."), ends()],
    }});
    let id = desk.start_chat(&script, "Ask");
    desk.wait_until(|desk| desk.statuses(&id) == ["ended"]);
    let child = children(&mut desk, &id).remove(0);
    let child = child["id"].as_str().unwrap();
    assert!(desk.trace_has(child, "to_agent", "This chat runs in jdesk"));
    assert!(desk.trace_has(child, "to_agent", &format!("artefacts/{child}\\n")));
    desk.wait_until(|desk| {
        let list = desk.client.result("artefacts.list", json!({}));
        let found = agent::rows_of(&list, "artefact");
        found.iter().any(|artefact| artefact["chat_id"] == child)
    });
    desk.close();
}

/// A request to call a tool of an MCP server, in the shape that the agent gives it.
fn asks_for(agent: &str, server: &str, tool: &str) -> Value {
    let call = match agent {
        "claude" => json!({
            "title": format!("{server}: {tool}"), "name": format!("mcp__{server}__{tool}"),
        }),
        _ => json!({
            "title": format!("MCP Tool {tool}"), "name": "call_mcp_tool",
            "args": { "Arguments": {}, "ServerName": server, "ToolName": tool },
        }),
    };
    let mut tool_call =
        json!({ "toolCallId": format!("{server} {tool}"), "kind": "other", "status": "pending" });
    let fields = tool_call.as_object_mut().unwrap();
    fields.extend(call.as_object().unwrap().clone());
    let options = json!([
        { "optionId": "always", "name": "Always", "kind": "allow_always" },
        { "optionId": "once", "name": "Yes", "kind": "allow_once" },
    ]);
    json!({ "ask": { "method": "session/request_permission", "params": { "toolCall": tool_call, "options": options } } })
}

fn answer_open_approval(desk: &mut Desk, id: &str) {
    desk.wait_for_state(id, "approval");
    let open = desk.listed("approval");
    let open = open.iter().find(|one| one["chat_id"] == id).unwrap();
    let params = json!({ "id": open["id"], "option_id": "once" });
    desk.client.result("approval.answer", params);
}

#[test]
fn the_wait_for_subagents_asks_nothing_of_the_user_and_every_other_tool_still_asks() {
    let home = tempfile::tempdir().unwrap();
    let mut desk = Desk::open_with(vec![("HOME", home.path().display().to_string())]);
    for agent in ["claude", "antigravity"] {
        let script = json!({ "prompts": {
            "Wait": [asks_for(agent, "jdesk", "wait_for_subagents"), ends()],
            "Start": [asks_for(agent, "jdesk", "start_subagent"), ends()],
            "Similar": [asks_for(agent, "tides", "wait_for_subagents"), ends()],
        }});
        let id = desk.start_chat_with(agent, &script, "Wait");
        desk.wait_until(|desk| desk.statuses(&id) == ["ended"]);
        let said = last_answer(&mut desk, &id);
        assert!(said.contains(r#""optionId":"once""#), "{said}");
        for prompt in ["Start", "Similar"] {
            desk.client
                .result("chat.prompt", json!({ "chat_id": id, "text": prompt }));
            answer_open_approval(&mut desk, &id);
            desk.wait_for_state(&id, "idle");
        }

        let allowed_by = |desk: &mut Desk| -> Vec<Value> {
            let approvals = desk.rows(&id, "approval");
            let of = |row: &Value| json!([row["answer"], row["extra"]["allowed_by"]]);
            approvals.iter().map(of).collect()
        };
        let expected = [
            json!(["once", "jdesk"]),
            json!(["once", null]),
            json!(["once", null]),
        ];
        assert_eq!(allowed_by(&mut desk), expected);
        // The trace alone says the same.
        let mut command = common::command(&desk.helper.data());
        let rebuilt = command.args(["rebuild", &id]).output().unwrap();
        assert!(rebuilt.status.success());
        assert_eq!(allowed_by(&mut desk), expected);
    }
    desk.close();
}

#[test]
fn a_server_of_the_users_with_the_same_name_still_asks() {
    let home = tempfile::tempdir().unwrap();
    let mut desk = Desk::open_with(vec![("HOME", home.path().display().to_string())]);
    let script = json!({ "prompts": { "Wait": [asks_for("claude", "jdesk", "wait_for_subagents"), ends()] } });
    let own = r#"{ "mcpServers": { "jdesk": { "command": "my-own" } } }"#;
    // A config that can't be read may have one too.
    for config in [own, "{ \"mcpServers\": "] {
        fs::write(home.path().join(".claude.json"), config).unwrap();
        let id = desk.start_chat(&script, "Wait");
        answer_open_approval(&mut desk, &id);
        desk.wait_for_state(&id, "idle");
        let approval = desk.rows(&id, "approval").remove(0);
        assert_eq!(approval["extra"]["allowed_by"], Value::Null);
    }
    desk.close_and_read_log();
}

#[test]
fn the_child_uses_an_offered_effort_and_keeps_it_when_it_continues() {
    let home = tempfile::Builder::new().suffix("_test").tempdir().unwrap();
    let script = json!({
        "commands": [],
        "recommended_effort": "high",
        "prompts": {
            "Ask for effort": [
                start_at_effort("Refused", Some("low")),
                start_at_effort("Explicit", Some("max")),
                start_at_effort("Recommended", None),
                "wait_for_cancel",
                ends()
            ],
            "Refused": [says("This prompt must not be sent."), ends()],
            "Explicit": [says("An explicit level."), ends()],
            "Recommended": [says("A recommended level."), ends()],
            "Continue": [says("The same level."), ends()]
        }
    });
    fs::write(home.path().join("fake-agent.json"), script.to_string()).unwrap();
    let mut desk = desk(home.path(), "4");
    desk.client
        .result("agents.check", json!({ "agent": "codex" }));
    let parent = desk.start_chat(&script, "Ask for effort");
    desk.wait_until(|desk| {
        let answers = desk.messages(&parent);
        answers
            .iter()
            .any(|answer| answer.contains("no effort level"))
            || children(desk, &parent).len() == 3
    });
    let answers = desk.messages(&parent);
    assert!(
        answers
            .iter()
            .any(|answer| answer.contains("no effort level") && answer.contains("high, max"))
    );
    wait_for_children(&mut desk, &parent, &["ended", "ended"]);
    let children = children(&mut desk, &parent);
    assert_eq!(children[0]["effort"], "max");
    assert_eq!(children[1]["effort"], "high");

    desk.wait_until(|desk| desk.scopes().len() == 1);
    let id = children[0]["id"].as_str().unwrap();
    desk.client
        .result("chat.prompt", json!({ "chat_id": id, "text": "Continue" }));
    desk.wait_until(|desk| desk.statuses(id) == ["ended", "ended"]);
    assert_eq!(
        desk.listed("chat")
            .iter()
            .find(|row| row["id"] == id)
            .unwrap()["effort"],
        "max"
    );
    assert!(desk.trace_has(id, "to_agent", "session/resume"));

    // A child whose model was changed to one with no levels still goes on.
    let id = children[1]["id"].as_str().unwrap();
    let pick = json!({ "chat_id": id, "option": "model", "value": "tiny" });
    desk.client.result("chat.setOption", pick);
    desk.client
        .result("chat.prompt", json!({ "chat_id": id, "text": "Continue" }));
    desk.wait_until(|desk| desk.statuses(id).len() == 2 && desk.statuses(id)[1] != "running");
    assert_eq!(desk.statuses(id), ["ended", "ended"]);
    cancel(&mut desk, &parent);
    desk.close();
}

fn start_at_effort(prompt: &str, effort: Option<&str>) -> Value {
    let mut call = starts("codex", prompt);
    let args = &mut call["call_tool"]["arguments"];
    args["model"] = json!("large");
    if let Some(effort) = effort {
        args["effort"] = json!(effort);
    }
    call
}
