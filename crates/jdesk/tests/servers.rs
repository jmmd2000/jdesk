//! The user's MCP servers, on jdesk's list and in the agents' own configs: which agent gets which of them, and where their
//! tokens never are.

// The lint allows `unwrap` in tests, but it can't tell that the helper functions here are test code.
#![allow(clippy::unwrap_used)]

#[path = "common/agent.rs"]
mod agent;
#[path = "common/browser.rs"]
mod browser;
mod common;

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};

use agent::{Desk, ends, says};
use serde_json::{Value, json};

/// Made up. The first one is sent with `Bearer` in front.
const HEADER_TOKEN: &str = "made-up-lantern-4417";
const VARIABLE_TOKEN: &str = "made-up-\"harbour\"-9023";

fn http_server(id: &str, name: &str, address: &str) -> Value {
    let header = json!({ "name": "Authorization", "value": format!("Bearer {HEADER_TOKEN}"), "is_secret": true });
    let connection = json!({ "kind": "http", "address": address, "headers": [header] });
    json!({ "id": id, "name": name, "is_on": true, "connection": connection })
}

fn command_server(id: &str, name: &str) -> Value {
    let variables = json!([
        { "name": "TIDES_TOKEN", "value": VARIABLE_TOKEN, "is_secret": true },
        { "name": "TIDES_PLACE", "value": "pier", "is_secret": false },
    ]);
    let connection = json!({ "kind": "command", "command": "tide-server", "arguments": ["--port", "4"], "variables": variables });
    json!({ "id": id, "name": name, "is_on": true, "connection": connection })
}

fn save(desk: &mut Desk, server: &Value) {
    let saved = desk
        .client
        .result("servers.save", json!({ "server": server }));
    assert_eq!(saved, json!({}));
}

/// A helper whose agents have this home folder, both for their own config and for what the fake agent writes down.
fn open(home: &Path) -> Desk {
    let home = home.display().to_string();
    Desk::open_with(vec![("HOME", home.clone()), ("FAKE_AGENT_HOME", home)])
}

/// What came with each session that was opened, as the fake agent wrote it down, oldest first.
fn sessions(home: &Path) -> Vec<Value> {
    let text = fs::read_to_string(home.join("servers.txt")).unwrap_or_default();
    // The last line may be half written.
    text.lines()
        .filter_map(|line| serde_json::from_str(line).ok())
        .collect()
}

/// Whether a session belongs to no chat. Its folder is then one of the helper's own empty ones.
fn is_beside(session: &Value) -> bool {
    session["folder"].as_str().unwrap().contains("/empty/")
}

/// The servers of the user that came with each session of a chat, oldest first. jdesk's own one comes too.
fn handed(home: &Path) -> Vec<Vec<Value>> {
    let of_chats = sessions(home)
        .into_iter()
        .filter(|session| !is_beside(session));
    of_chats
        .map(|session| {
            let mut servers = session["servers"].as_array().unwrap().clone();
            servers.retain(|server| server["name"] != "jdesk");
            servers
        })
        .collect()
}

fn names(servers: &[Value]) -> Vec<&str> {
    servers
        .iter()
        .map(|server| server["name"].as_str().unwrap())
        .collect()
}

/// Every file below the folder.
fn files_in(folder: &Path) -> Vec<PathBuf> {
    let mut files = Vec::new();
    for entry in fs::read_dir(folder).unwrap() {
        let entry = entry.unwrap();
        let kind = entry.file_type().unwrap();
        if kind.is_dir() {
            files.extend(files_in(&entry.path()));
        } else if kind.is_file() {
            files.push(entry.path());
        }
    }
    files
}

/// The files of the data folder that have one of the tokens in them, packed files included.
fn files_with_a_token(data: &Path) -> Vec<PathBuf> {
    // The second one has quotes in it, so its last word stands for it in any way of writing it.
    files_with(data, &[HEADER_TOKEN, "harbour"])
}

fn files_with(data: &Path, texts: &[&str]) -> Vec<PathBuf> {
    let has_text = |file: &PathBuf| {
        let mut bytes = fs::read(file).unwrap();
        if file.extension().is_some_and(|extension| extension == "zst") {
            bytes = zstd::decode_all(bytes.as_slice()).unwrap();
        }
        texts.iter().any(|text| {
            bytes
                .windows(text.len())
                .any(|window| window == text.as_bytes())
        })
    };
    files_in(data).into_iter().filter(has_text).collect()
}

fn write(home: &Path, file: &str, text: &str) {
    let file = home.join(file);
    fs::create_dir_all(file.parent().unwrap()).unwrap();
    fs::write(file, text).unwrap();
}

#[test]
fn each_agent_gets_the_servers_that_its_own_config_lacks() {
    let home = tempfile::tempdir().unwrap();
    let write = |file: &str, text: &str| write(home.path(), file, text);
    // Each has one of the servers: by its name, by its address, and by its name with another address.
    write(
        ".claude.json",
        r#"{ "mcpServers": { "tides": { "command": "my-tides", "env": { "A": "b" } } } }"#,
    );
    write(
        ".codex/config.toml",
        "[mcp_servers.my-notes]\nurl = \"https://Notes.example/mcp/\"\n",
    );
    write(
        ".gemini/config/mcp_config.json",
        r#"{ "mcpServers": { "lamps": { "serverUrl": "https://other.example" } } }"#,
    );
    let mut desk = open(home.path());
    save(
        &mut desk,
        &http_server("one", "notes", "https://notes.example/mcp"),
    );
    save(&mut desk, &command_server("two", "tides"));
    save(
        &mut desk,
        &http_server("three", "lamps", "https://lamps.example"),
    );
    let mut off = http_server("four", "bells", "https://bells.example");
    off["is_on"] = json!(false);
    save(&mut desk, &off);

    let script = json!({ "prompts": { "Hello": [says("Hello."), ends()] } });
    for (place, (agent, expected)) in [
        ("claude", ["notes", "lamps"]),
        ("codex", ["tides", "lamps"]),
        ("antigravity", ["notes", "tides"]),
    ]
    .into_iter()
    .enumerate()
    {
        let id = desk.start_chat_with(agent, &script, "Hello");
        desk.wait_until(|desk| desk.statuses(&id) == ["ended"]);
        assert_eq!(names(&handed(home.path())[place]), expected, "{agent}");
    }
    assert_eq!(
        handed(home.path())[2],
        [
            json!({
                "type": "http",
                "name": "notes",
                "url": "https://notes.example/mcp",
                "headers": [{ "name": "Authorization", "value": format!("Bearer {HEADER_TOKEN}") }],
            }),
            json!({
                "name": "tides",
                "command": "tide-server",
                "args": ["--port", "4"],
                "env": [
                    { "name": "TIDES_TOKEN", "value": VARIABLE_TOKEN },
                    { "name": "TIDES_PLACE", "value": "pier" },
                ],
            }),
        ]
    );
    desk.close();
}

#[test]
fn a_server_in_the_folder_of_the_chat_is_not_handed_over_again() {
    let home = tempfile::tempdir().unwrap();
    let mut desk = open(home.path());
    save(&mut desk, &command_server("two", "tides"));
    let script = json!({ "prompts": { "Hello": [says("Hello."), ends()] } });
    let folder = desk.folder("work", &script);
    fs::create_dir(folder.join(".agents")).unwrap();
    let own = r#"{ "mcpServers": { "tides": { "command": "own-tides" } } }"#;
    fs::write(folder.join(".agents/mcp_config.json"), own).unwrap();
    let params = json!({ "folder": folder, "agent": "antigravity", "text": "Hello" });
    let started = desk.client.result("chat.start", params);
    let id = started["chat_id"].as_str().unwrap().to_string();
    desk.wait_until(|desk| desk.statuses(&id) == ["ended"]);
    assert_eq!(handed(home.path())[0], Vec::<Value>::new());
    desk.close();
}

#[test]
fn a_session_that_belongs_to_no_chat_gets_no_server() {
    let home = tempfile::tempdir().unwrap();
    let mut desk = open(home.path());
    save(&mut desk, &command_server("two", "tides"));
    // The first list has every agent asked what it offers.
    desk.client.result("agents.list", json!({}));
    desk.wait_until(|_| sessions(home.path()).len() >= 3);
    for session in sessions(home.path()) {
        assert!(is_beside(&session));
        assert_eq!(session["servers"], json!([]));
    }
    desk.wait_until(|desk| desk.times_logged("what it offers") == 3);
    desk.close();
}

#[test]
fn a_chat_gets_a_new_server_when_it_next_wakes() {
    let home = tempfile::tempdir().unwrap();
    let mut desk = open(home.path());
    save(
        &mut desk,
        &http_server("one", "notes", "https://notes.example/mcp"),
    );
    let script = json!({ "prompts": { "Hello": [says("Hello."), ends()] } });
    let id = desk.start_chat(&script, "Hello");
    desk.wait_until(|desk| desk.statuses(&id) == ["ended"]);
    save(&mut desk, &command_server("two", "tides"));
    desk.client
        .result("servers.remove", json!({ "server_id": "one" }));
    let hello = json!({ "chat_id": id, "text": "Hello" });
    desk.client.result("chat.prompt", hello.clone());
    desk.wait_until(|desk| desk.statuses(&id) == ["ended", "ended"]);
    // It was awake, so no session was opened.
    assert_eq!(handed(home.path()).len(), 1);

    desk.helper.restart();
    desk.client = desk.helper.connect();
    desk.client.result("chat.prompt", hello);
    desk.wait_until(|desk| desk.statuses(&id).len() == 3);
    desk.wait_until(|desk| desk.statuses(&id)[2] == "ended");
    let handed = handed(home.path());
    assert_eq!(handed.len(), 2);
    assert_eq!(names(&handed[0]), ["notes"]);
    assert_eq!(names(&handed[1]), ["tides"]);
    assert!(desk.trace_has(&id, "to_agent", r#""method":"session/resume""#));
    desk.close();
}

#[test]
fn a_token_is_only_in_the_file_of_the_servers() {
    let home = tempfile::tempdir().unwrap();
    let mut desk = open(home.path());
    save(
        &mut desk,
        &http_server("one", "notes", "https://notes.example/mcp"),
    );
    save(&mut desk, &command_server("two", "tides"));

    // What the agent repeats goes to the trace, the database, the content files and the search.
    let failed =
        json!({ "fail": { "code": -32603, "message": format!("No entry with {HEADER_TOKEN}") } });
    let script = json!({ "prompts": {
        "Tell me": [{ "tell_servers": null }, ends()],
        "Fail": [{ "tell_servers": null }, failed],
    } });
    let id = desk.start_chat(&script, "Tell me");
    desk.wait_until(|desk| desk.statuses(&id) == ["ended"]);
    let fail = json!({ "chat_id": id, "text": "Fail" });
    desk.client.result("chat.prompt", fail);
    desk.wait_until(|desk| desk.statuses(&id).len() == 2);
    desk.wait_until(|desk| desk.statuses(&id)[1] != "running");
    let refusing = json!({ "refuses_sessions": true });
    let refused = desk.start_chat(&refusing, "Hello");
    let chat = desk.wait_for_chat(&refused, |chat| !chat["last_error"].is_null());
    let reason = chat["last_error"].as_str().unwrap();
    assert!(reason.contains("[secret hidden]"), "{reason}");

    // The agent did get them, and did repeat them.
    let servers = handed(home.path()).remove(0);
    assert_eq!(servers[1]["env"][0]["value"], VARIABLE_TOKEN);
    let said = desk.messages(&id).join("\n");
    assert!(said.contains("Bearer [secret hidden]") || said.contains("\"[secret hidden]\""));
    assert!(desk.trace_has(&id, "stderr", "[secret hidden]"));
    assert!(desk.trace_has(
        &id,
        "to_agent",
        r#""mcpServers":[{"name":"notes"},{"name":"tides"},{"name":"jdesk"}]"#
    ));

    // A save that fails may be one with a token in it.
    let mut broken = http_server("three", "lamps", "https://lamps.example");
    broken["connection"]["headers"] = json!(HEADER_TOKEN);
    let mut short = command_server("four", "bells");
    short["connection"]["variables"][0]["value"] = json!("bell\nharbour");
    for server in [broken, short] {
        let reply = desk.client.ask("servers.save", json!({ "server": server }));
        assert_eq!(reply["error"]["data"]["code"], "bad_params");
        let text = reply.to_string();
        assert!(!text.contains(HEADER_TOKEN) && !text.contains("harbour"));
    }
    let list = desk.client.result("servers.list", json!({}));
    let text = list.to_string();
    assert!(!text.contains(HEADER_TOKEN) && !text.contains("harbour"));
    let headers = &list["servers"][0]["connection"]["headers"];
    let shown = json!([{ "name": "Authorization", "value": null, "is_secret": true }]);
    assert_eq!(*headers, shown);

    let data = desk.helper.data();
    let file = data.join("servers.json");
    // While the helper runs, the newest rows are in the database's log, and the traces are not packed yet.
    assert_eq!(files_with_a_token(&data), std::slice::from_ref(&file));
    let mode = fs::metadata(&file).unwrap().permissions().mode();
    assert_eq!(mode & 0o777, 0o600);
    desk.helper.stop();
    assert_eq!(files_with_a_token(&data), [file]);
    desk.close();
}

#[test]
fn a_broken_list_is_named_without_its_text_and_is_not_written_over() {
    let home = tempfile::tempdir().unwrap();
    let mut desk = open(home.path());
    let file = desk.helper.data().join("servers.json");
    let broken = format!("[{{ \"id\": \"{HEADER_TOKEN}\" ");
    fs::write(&file, &broken).unwrap();
    let server = command_server("two", "tides");
    let reply = desk.client.ask("servers.save", json!({ "server": server }));
    assert_eq!(reply["error"]["data"]["code"], "internal");
    let script = json!({ "prompts": { "Hello": [says("Hello."), ends()] } });
    let id = desk.start_chat(&script, "Hello");
    desk.wait_until(|desk| desk.statuses(&id) == ["ended"]);
    assert_eq!(fs::read_to_string(&file).unwrap(), broken);
    let log = desk.close_and_read_log();
    assert!(log.contains("servers.json can't be understood"), "{log}");
    assert!(!log.contains(HEADER_TOKEN));
}

/// A call to a tool of a server, in the shape that each agent gives it.
fn server_call(agent: &str, id: &str, server: &str, tool: &str) -> Value {
    let own = match agent {
        "claude" => json!({
            "title": format!("{server}: {tool}"),
            "_meta": { "claudeCode": { "toolName": format!("mcp__{server}__{tool}") } },
        }),
        "codex" => json!({
            "title": format!("{server}: {tool}"),
            "rawInput": { "server": server, "tool": tool, "arguments": {} },
            "_meta": { "is_mcp_tool_call": true },
        }),
        _ => json!({
            "title": format!("MCP Tool {tool}"),
            "name": "call_mcp_tool",
            "args": { "Arguments": {}, "ServerName": server, "ToolName": tool },
        }),
    };
    let mut call = json!({ "sessionUpdate": "tool_call", "toolCallId": id, "kind": "other", "status": "completed" });
    call.as_object_mut()
        .unwrap()
        .extend(own.as_object().unwrap().clone());
    json!({ "update": call })
}

#[test]
fn a_chat_tells_its_servers_and_how_often_it_has_called_them() {
    let home = tempfile::tempdir().unwrap();
    let own = r#"{ "mcpServers": {
        "tides": { "command": "my-tides", "env": { "A": "a-hidden-value" } },
        "asleep": { "serverUrl": "https://asleep.example", "disabled": true }
    } }"#;
    let of_claude = r#"{ "mcpServers": { "tides": { "command": "my-tides", "env": { "A": "a-hidden-value" } } } }"#;
    fs::write(home.path().join(".claude.json"), of_claude).unwrap();
    fs::create_dir_all(home.path().join(".gemini/config")).unwrap();
    fs::write(home.path().join(".gemini/config/mcp_config.json"), own).unwrap();
    fs::create_dir_all(home.path().join(".codex")).unwrap();
    let own = "[mcp_servers.tides]\ncommand = \"my-tides\"\n[mcp_servers.asleep]\ncommand = \"x\"\nenabled = false\n";
    fs::write(home.path().join(".codex/config.toml"), own).unwrap();
    let mut desk = open(home.path());
    save(
        &mut desk,
        &http_server("one", "notes", "https://notes.example/mcp"),
    );
    // How each agent tells of a server from the client that did not start. Antigravity tells nothing.
    let failed = |agent: &str| match agent {
        "claude" => json!({ "update": {
            "sessionUpdate": "agent_message_chunk", "content": { "type": "text", "text": "It failed." },
            "_meta": { "claudeCode": { "kind": "mcpServerStatus", "server": "notes", "status": "failed" } },
        } }),
        "codex" => json!({ "update": {
            "sessionUpdate": "tool_call", "toolCallId": "mcp_startup.notes.6d0c", "kind": "other",
            "title": "mcp__notes__startup", "status": "failed",
        } }),
        _ => says("Nothing to tell."),
    };
    for (agent, state) in [
        ("claude", json!("failed")),
        ("codex", json!("failed")),
        ("antigravity", Value::Null),
    ] {
        let call = |id, server, tool| server_call(agent, id, server, tool);
        let mut refused = call("5", "tides", "read");
        refused["update"]["status"] = json!("cancelled");
        let script = json!({ "prompts": { "Hello": [
            refused,
            failed(agent), call("1", "tides", "read"), call("2", "tides", "list"), call("3", "tides", "list"),
            call("4", "plugin_lamps", "light"), ends(),
        ] } });
        let id = desk.start_chat_with(agent, &script, "Hello");
        desk.wait_until(|desk| desk.statuses(&id) == ["ended"]);
        let reply = desk.client.result("chat.servers", json!({ "chat_id": id }));
        let tides = json!([{ "name": "list", "calls": 2 }, { "name": "read", "calls": 1 }]);
        let mut expected = vec![
            json!({ "name": "tides", "origin": "agent", "state": null, "tools": tides, "turns": [{ "turn": 1, "calls": 3 }] }),
            json!({ "name": "notes", "origin": "jdesk", "state": state, "tools": [], "turns": [] }),
        ];
        expected.push(json!({
            "name": "plugin_lamps", "origin": null, "state": null,
            "tools": [{ "name": "light", "calls": 1 }], "turns": [{ "turn": 1, "calls": 1 }],
        }));
        assert_eq!(reply["servers"], json!(expected), "{agent}");
        assert!(!reply.to_string().contains("a-hidden-value"));
    }
    let unknown = desk
        .client
        .ask("chat.servers", json!({ "chat_id": "none" }));
    assert_eq!(unknown["error"]["data"]["code"], "unknown_chat");
    desk.close();
}

#[test]
fn the_calls_of_a_server_are_told_by_the_turn_they_were_made_in() {
    let mut desk = Desk::open();
    let call = |id| server_call("claude", id, "tides", "read");
    let script = json!({ "prompts": {
        "Read": [call("1"), call("2"), ends()],
        "Rest": [says("Nothing to read."), ends()],
        "Wait": [call("3"), "wait_for_cancel", { "end": { "stopReason": "cancelled" } }],
    } });
    let id = desk.start_chat(&script, "Read");
    for (position, text) in ["Rest", "Wait"].into_iter().enumerate() {
        desk.wait_until(|desk| desk.statuses(&id) == vec!["ended"; position + 1]);
        let params = json!({ "chat_id": id, "text": text });
        desk.client.result("chat.prompt", params);
    }
    // The last turn still runs.
    desk.wait_until(|desk| desk.rows(&id, "tool_call").len() == 3);
    let reply = desk.client.result("chat.servers", json!({ "chat_id": id }));
    assert_eq!(reply["turns"], 3);
    let turns = json!([{ "turn": 1, "calls": 2 }, { "turn": 3, "calls": 1 }]);
    assert_eq!(reply["servers"][0]["turns"], turns);
    let turn_id = desk.rows(&id, "turn")[2]["id"].clone();
    let cancel = json!({ "chat_id": id, "turn_id": turn_id });
    desk.client.result("chat.cancel", cancel);
    desk.wait_until(|desk| desk.statuses(&id)[2] == "cancelled");
    desk.close();
}

#[test]
fn a_name_has_an_image_that_was_uploaded_until_it_is_taken_away() {
    let mut desk = Desk::open();
    let sign_in = desk.helper.sign_in();
    let upload = |bytes: &[u8]| {
        let reply = desk.helper.upload(&sign_in, bytes);
        let body: Value = serde_json::from_str(&reply.body).unwrap();
        body["hash"].clone()
    };
    let image = b"\x89PNG\r\n\x1a\nmade up";
    let mut large = image.to_vec();
    large.resize(1024 * 1024 + 1, 0);
    let svg = b"<svg xmlns=\"http://www.w3.org/2000/svg\"><script>alert(1)</script></svg>";
    let (kept, large, svg) = (upload(image), upload(&large), upload(svg));

    // No server has the name.
    let set = |hash: &Value| json!({ "server": "my tides", "hash": hash });
    desk.client.result("servers.setImage", set(&kept));
    for (hash, code) in [
        (large, "bad_params"),
        (svg, "bad_params"),
        (json!("0".repeat(64)), "content_missing"),
        (json!("../servers.json"), "content_missing"),
    ] {
        let refused = desk.client.ask("servers.setImage", set(&hash));
        assert_eq!(refused["error"]["data"]["code"], code, "{hash}");
    }
    let images = desk.client.result("servers.images", json!({}));
    assert_eq!(
        images["images"],
        json!([{ "server": "my tides", "hash": kept }])
    );
    desk.client.result("servers.setImage", set(&Value::Null));
    let images = desk.client.result("servers.images", json!({}));
    assert_eq!(images["images"], json!([]));
    desk.close();
}

/// Made up. Each is what one agent's config has in its own way.
const CLAUDE_KEY: &str = "made-up-ferry-3301";
const CODEX_KEY: &str = "made-up-crane-8842";
const ANTIGRAVITY_KEY: &str = "made-up-gull-5519";

/// Gives each agent a server of its own, with a key in it. Codex names a variable that has the key.
fn write_a_server_for_each_agent(home: &Path) {
    let of_claude = json!({ "numStartups": 4, "mcpServers": {
        "ferries": {
            "type": "http",
            "url": "https://ferries.example/mcp",
            "headers": { "Authorization": format!("Bearer {CLAUDE_KEY}") },
        },
        "piers": { "type": "http", "url": "https://piers.example/mcp" },
    } });
    write(home, ".claude.json", &of_claude.to_string());
    let of_codex = "model = \"made-up\"\n[mcp_servers.cranes]\nurl = \"https://cranes.example/mcp\"\nbearer_token_env_var = \"CRANES_KEY\"\n";
    write(home, ".codex/config.toml", of_codex);
    let of_antigravity = json!({ "mcpServers": {
        "gulls": { "command": "count-gulls", "args": ["--port", "4"], "env": { "GULLS_KEY": ANTIGRAVITY_KEY } },
    } });
    let file = ".gemini/config/mcp_config.json";
    write(home, file, &of_antigravity.to_string());
}

fn open_with_key(home: &Path) -> Desk {
    let home = home.display().to_string();
    Desk::open_with(vec![
        ("HOME", home.clone()),
        ("FAKE_AGENT_HOME", home),
        ("CRANES_KEY", CODEX_KEY.to_string()),
    ])
}

fn found(desk: &mut Desk) -> Vec<Value> {
    let reply = desk.client.result("servers.found", json!({}));
    reply["servers"].as_array().unwrap().clone()
}

/// The state of each server that was found, with its name.
fn states(desk: &mut Desk) -> Vec<(String, String)> {
    let text = |value: &Value| value.as_str().unwrap().to_string();
    let found = found(desk);
    found
        .iter()
        .map(|server| (text(&server["name"]), text(&server["sharing"])))
        .collect()
}

fn state(name: &str, sharing: &str) -> (String, String) {
    (name.to_string(), sharing.to_string())
}

fn share(desk: &mut Desk, server: &str, agent: &str, is_on: bool) {
    let params = json!({ "server": server, "agent": agent, "is_on": is_on });
    assert_eq!(desk.client.result("servers.share", params), json!({}));
}

/// Starts a chat and gives the servers that jdesk handed to its agent.
fn handed_to_a_new_chat(desk: &mut Desk, home: &Path, agent: &str) -> Vec<Value> {
    let script = json!({ "prompts": { "Hello": [says("Hello."), ends()] } });
    let id = desk.start_chat_with(agent, &script, "Hello");
    desk.wait_until(|desk| desk.statuses(&id) == ["ended"]);
    handed(home).pop().unwrap()
}

#[test]
fn a_server_of_one_agent_reaches_the_others_once_it_is_switched_on() {
    let home = tempfile::tempdir().unwrap();
    let home = home.path();
    write_a_server_for_each_agent(home);
    let mut desk = open_with_key(home);
    let row = |name: &str, agent: &str, sharing: &str, has_token: bool| json!({ "name": name, "agents": [agent], "listed_id": null, "sharing": sharing, "has_token": has_token });
    let expected = [
        row("cranes", "codex", "off", true),
        row("ferries", "claude", "off", true),
        row("gulls", "antigravity", "off", true),
        row("piers", "claude", "needs_sign_in", false),
    ];
    assert_eq!(found(&mut desk), expected);
    let nothing = handed_to_a_new_chat(&mut desk, home, "codex");
    assert_eq!(nothing, Vec::<Value>::new());

    for (server, agent) in [
        ("ferries", "claude"),
        ("cranes", "codex"),
        ("gulls", "antigravity"),
    ] {
        share(&mut desk, server, agent, true);
    }
    let with_key = |name: &str, key: &str| {
        json!({
            "type": "http",
            "name": name,
            "url": format!("https://{name}.example/mcp"),
            "headers": [{ "name": "Authorization", "value": format!("Bearer {key}") }],
        })
    };
    let ferries = with_key("ferries", CLAUDE_KEY);
    let cranes = with_key("cranes", CODEX_KEY);
    let gulls = json!({
        "name": "gulls",
        "command": "count-gulls",
        "args": ["--port", "4"],
        "env": [{ "name": "GULLS_KEY", "value": ANTIGRAVITY_KEY }],
    });
    for (agent, expected) in [
        ("claude", [&cranes, &gulls]),
        ("codex", [&ferries, &gulls]),
        ("antigravity", [&ferries, &cranes]),
    ] {
        let handed = handed_to_a_new_chat(&mut desk, home, agent);
        assert_eq!(handed.iter().collect::<Vec<&Value>>(), expected, "{agent}");
    }
    // The set-up check says the same.
    let setup = desk.client.result("setup.get", json!({}));
    let of_codex = &setup["agents"][1]["servers"];
    let from_jdesk = json!({ "name": "ferries", "from": "jdesk", "has_token": true });
    assert!(of_codex.as_array().unwrap().contains(&from_jdesk));

    share(&mut desk, "ferries", "claude", false);
    let handed = handed_to_a_new_chat(&mut desk, home, "codex");
    assert_eq!(names(&handed), ["gulls"]);
    desk.close();
}

#[test]
fn a_key_of_an_agents_own_server_is_written_nowhere() {
    let home = tempfile::tempdir().unwrap();
    let home = home.path();
    write_a_server_for_each_agent(home);
    let mut desk = open_with_key(home);
    for (server, agent) in [
        ("ferries", "claude"),
        ("cranes", "codex"),
        ("gulls", "antigravity"),
    ] {
        share(&mut desk, server, agent, true);
    }
    // Every agent repeats all that it was given, also the ones that have a server by themselves.
    let all = format!("{CLAUDE_KEY} {CODEX_KEY} {ANTIGRAVITY_KEY} https://ferries.example/mcp");
    let failed = json!({ "fail": { "code": -32603, "message": format!("No entry with {all}") } });
    let script = json!({ "prompts": {
        "Tell me": [{ "tell_servers": null }, says(&all), ends()],
        "Fail": [{ "tell_servers": null }, failed],
    } });
    let mut replies = Vec::new();
    for agent in ["claude", "codex", "antigravity"] {
        let id = desk.start_chat_with(agent, &script, "Tell me");
        desk.wait_until(|desk| desk.statuses(&id) == ["ended"]);
        desk.client
            .result("chat.prompt", json!({ "chat_id": id, "text": "Fail" }));
        desk.wait_until(|desk| desk.statuses(&id).len() == 2);
        desk.wait_until(|desk| desk.statuses(&id)[1] != "running");
        let said = desk.messages(&id).join("\n");
        assert!(said.contains("[secret hidden]"), "{said}");
        replies.push(said);
        replies.push(desk.chat(&id).to_string());
        let servers = desk.client.result("chat.servers", json!({ "chat_id": id }));
        replies.push(servers.to_string());
        let refused = desk.start_chat_with(agent, &json!({ "refuses_sessions": true }), "Hello");
        let chat = desk.wait_for_chat(&refused, |chat| !chat["last_error"].is_null());
        replies.push(chat.to_string());
    }
    for method in ["servers.found", "servers.list", "setup.get"] {
        replies.push(desk.client.result(method, json!({})).to_string());
    }
    let ends = ["ferry-3301", "crane-8842", "gull-5519"];
    let addresses = ["ferries.example", "cranes.example", "count-gulls"];
    for reply in &replies {
        for text in ends.iter().chain(&addresses[..2]) {
            assert!(!reply.contains(text), "{text} is in {reply}");
        }
    }
    let found = desk.client.result("servers.found", json!({})).to_string();
    assert!(!found.contains(addresses[2]));

    let data = desk.helper.data();
    // The variables of the login shell are kept there, as they are without any server.
    let kept = [data.join("environment.json")];
    let texts = [&ends[..], &addresses[..2]].concat();
    assert_eq!(files_with(&data, &texts), kept);
    desk.helper.stop();
    assert_eq!(files_with(&data, &texts), kept);
    desk.close();
}

#[test]
fn a_server_that_its_agent_no_longer_has_is_not_handed_on_until_it_is_back() {
    let home = tempfile::tempdir().unwrap();
    let home = home.path();
    let config = |address: &str| {
        json!({ "mcpServers": { "lamps": { "url": address, "type": "http" } } }).to_string()
    };
    write(home, ".claude.json", &config("http://127.0.0.1:4/old"));
    let mut desk = open(home);
    share(&mut desk, "lamps", "claude", true);
    let handed = handed_to_a_new_chat(&mut desk, home, "codex");
    assert_eq!(handed[0]["url"], "http://127.0.0.1:4/old");

    for gone in ["{}", "{ \"mcpServers\": { \"a-cut-off-name"] {
        write(home, ".claude.json", gone);
        assert_eq!(found(&mut desk), Vec::<Value>::new());
        let handed = handed_to_a_new_chat(&mut desk, home, "codex");
        assert_eq!(handed, Vec::<Value>::new());
    }
    fs::remove_file(home.join(".claude.json")).unwrap();
    assert_eq!(found(&mut desk), Vec::<Value>::new());

    write(home, ".claude.json", &config("http://127.0.0.1:4/new"));
    assert_eq!(states(&mut desk), [state("lamps", "on")]);
    let handed = handed_to_a_new_chat(&mut desk, home, "codex");
    assert_eq!(handed[0]["url"], "http://127.0.0.1:4/new");
    let log = desk.close_and_read_log();
    assert!(log.contains("could not read the MCP servers in"), "{log}");
    assert!(log.contains(".claude.json"));
    assert!(!log.contains("a-cut-off-name"));
}

#[test]
fn only_one_server_of_a_name_can_be_switched_on() {
    let home = tempfile::tempdir().unwrap();
    let home = home.path();
    let of_claude = r#"{ "mcpServers": {
        "tides": { "command": "tides" },
        "ropes": { "command": "ropes" },
        "piers": { "type": "http", "url": "https://piers.example/mcp" }
    } }"#;
    write(home, ".claude.json", of_claude);
    let of_codex =
        "[mcp_servers.tides]\ncommand = \"other\"\n[mcp_servers.ropes]\ncommand = \"ropes\"\n";
    write(home, ".codex/config.toml", of_codex);
    let mut desk = open(home);
    share(&mut desk, "tides", "codex", true);
    let rows: Vec<Value> = found(&mut desk)
        .iter()
        .map(|row| json!([row["name"], row["agents"], row["sharing"]]))
        .collect();
    let expected = [
        json!(["piers", ["claude"], "needs_sign_in"]),
        json!(["ropes", ["claude", "codex"], "off"]),
        json!(["tides", ["claude"], "name_taken"]),
        json!(["tides", ["codex"], "on"]),
    ];
    assert_eq!(rows, expected);
    for (server, agent) in [
        ("tides", "claude"),
        ("piers", "claude"),
        ("ropes", "antigravity"),
        ("no-such", "codex"),
    ] {
        let params = json!({ "server": server, "agent": agent, "is_on": true });
        let refused = desk.client.ask("servers.share", params);
        assert_eq!(refused["error"]["data"]["code"], "bad_params", "{server}");
    }
    let handed = handed_to_a_new_chat(&mut desk, home, "antigravity");
    assert_eq!(handed.len(), 1);
    assert_eq!(handed[0]["command"], "other");
    // Claude keeps its own server of that name.
    let handed = handed_to_a_new_chat(&mut desk, home, "claude");
    assert_eq!(handed, Vec::<Value>::new());

    // A server of jdesk's own list goes before one of an agent.
    save(&mut desk, &command_server("two", "tides"));
    let taken = state("tides", "name_taken");
    assert_eq!(states(&mut desk)[2..], [taken.clone(), taken]);
    let handed = handed_to_a_new_chat(&mut desk, home, "antigravity");
    assert_eq!(handed.len(), 1);
    assert_eq!(handed[0]["command"], "tide-server");
    desk.close();
}
