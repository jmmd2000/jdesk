//! Uses the API of a running helper the way a browser does.

// The lint allows `unwrap` in tests, but it can't tell that the helper functions here are test code.
#![allow(clippy::unwrap_used)]

#[path = "common/browser.rs"]
mod browser;
mod common;

use std::collections::HashMap;

use browser::{Helper, PAGE, SignIn};
use jdesk_core::api::API_VERSION;
use serde_json::{Value, json};
use tungstenite::Message;

/// Writes one chat with one turn, and returns the change number.
fn write_chat(helper: &Helper) -> i64 {
    helper.write(&[
            chat("chat", 1),
            json!({ "table": "segment", "id": "segment", "fields": {
                "chat_id": "chat", "position": 1, "agent": "claude", "source": "live", "started_at": 1,
            }}),
            json!({ "table": "turn", "id": "turn", "fields": {
                "segment_id": "segment", "position": 1, "kind": "prompt", "status": "running", "started_at": 1,
            }}),
        ])
}

fn chat(id: &str, last_activity_at: i64) -> Value {
    json!({ "table": "chat", "id": id, "fields": {
        "folder": "/work/lists", "origin": "jdesk", "created_at": 1, "last_activity_at": last_activity_at,
    }})
}

fn message(id: &str, position: i64, text: &str) -> Value {
    json!({ "table": "message", "id": id, "fields": {
        "chat_id": "chat", "turn_id": "turn", "position": position, "role": "agent", "text": text,
    }})
}

fn ids(rows: &Value) -> Vec<String> {
    let id = |row: &Value| row["row"]["id"].as_str().unwrap().to_string();
    rows.as_array().unwrap().iter().map(id).collect()
}

#[test]
fn health_answers_with_no_cookie() {
    let helper = Helper::start();
    let reply = helper.get("/health", &[]);

    assert_eq!(reply.status, 200);
    assert_eq!(reply.header("cache-control"), Some("no-store"));
    let body: Value = serde_json::from_str(&reply.body).unwrap();
    assert_eq!(body["status"], "ok");
    let fields: Vec<&String> = body.as_object().unwrap().keys().collect();
    assert_eq!(fields, ["status", "version", "gitSHA", "builtAt"]);
}

#[test]
fn a_start_address_signs_in_once_and_the_cookie_outlives_a_restart() {
    let mut helper = Helper::start();
    let origin = helper.origin();
    assert_eq!(helper.try_connect(&[("origin", &origin)]).err(), Some(401));
    assert_eq!(helper.get("/api", &[]).status, 401);

    let start = helper.start_path();
    let reply = helper.get(&start, &[]);
    assert_eq!(reply.status, 303);
    let set_cookie = reply.header("set-cookie").unwrap().to_string();
    assert!(set_cookie.starts_with(&format!("jdesk_{}=", helper.port)));
    assert!(set_cookie.contains("; HttpOnly; SameSite=Strict"));

    let second = helper.get(&start, &[]);
    assert_eq!(second.status, 403);
    assert_eq!(second.header("set-cookie"), None);

    let cookie = set_cookie.split(';').next().unwrap();
    let headers = [("cookie", cookie), ("origin", origin.as_str())];
    assert!(helper.try_connect(&headers).is_ok());
    helper.restart();
    assert!(helper.try_connect(&headers).is_ok());
}

#[test]
fn a_start_address_leads_to_the_chat_it_names_and_nowhere_else() {
    let helper = Helper::start();
    for (to, place) in [("/chat/a-1", "/chat/a-1"), ("//example.com", "/")] {
        let reply = helper.get(&format!("{}&to={to}", helper.start_path()), &[]);
        let location = reply.header("location").unwrap();
        assert!(location.starts_with(&format!("{place}#page_secret=")));
    }
}

#[test]
fn the_cookie_alone_does_not_open_the_api() {
    let mut helper = Helper::start();
    let origin = helper.origin();
    let sign_in = helper.sign_in();
    let other_browser = helper.sign_in();
    let hello = |helper: &Helper, params: Value| {
        let headers = [("cookie", sign_in.cookie.as_str()), ("origin", &origin)];
        let mut client = helper.try_connect(&headers).unwrap();
        let reply = client.ask("hello", params);
        if reply["error"].is_object() {
            assert_eq!(client.next(), None);
        }
        reply
    };

    for page_secret in [Value::Null, json!(""), json!(other_browser.page_secret)] {
        let reply = hello(
            &helper,
            json!({ "api_version": API_VERSION, "page_secret": page_secret }),
        );
        assert_eq!(reply["error"]["data"]["code"], "not_signed_in");
    }
    let reply = hello(&helper, json!({ "api_version": API_VERSION }));
    assert_eq!(reply["error"]["data"]["code"], "not_signed_in");

    helper.restart();
    assert!(hello(&helper, sign_in.hello())["result"].is_object());
}

#[test]
fn a_page_on_another_local_port_can_not_use_the_api() {
    let helper = Helper::start();
    let SignIn { cookie, .. } = helper.sign_in();
    let other_page = "http://127.0.0.1:3000";
    let localhost = format!("localhost:{}", helper.port);

    let from_other_page = helper.try_connect(&[("cookie", &cookie), ("origin", other_page)]);
    assert_eq!(from_other_page.err(), Some(403));
    let no_origin = helper.try_connect(&[("cookie", &cookie)]);
    assert_eq!(no_origin.err(), Some(403));
    let from_localhost = helper.try_connect(&[
        ("cookie", &cookie),
        ("origin", &format!("http://{localhost}")),
        ("host", &localhost),
    ]);
    assert_eq!(from_localhost.err(), Some(403));

    for headers in [
        ("Host", localhost.as_str()),
        ("Origin", other_page),
        ("Sec-Fetch-Site", "same-site"),
    ] {
        for path in ["/", "/health", "/start?token=none"] {
            assert_eq!(helper.get(path, &[headers]).status, 403, "{headers:?}");
        }
    }
    assert_eq!(helper.request("POST", "/api", &[]).status, 403);
}

#[test]
fn a_cookie_of_the_same_name_from_another_page_does_not_block_the_sign_in() {
    let helper = Helper::start();
    let origin = helper.origin();
    let other = format!("jdesk_{}=other", helper.port);
    let both = format!("{other}; {}", helper.sign_in().cookie);

    let connect = |cookie: &str| helper.try_connect(&[("cookie", cookie), ("origin", &origin)]);
    assert!(connect(&both).is_ok());
    assert_eq!(connect(&other).err(), Some(401));
}

#[test]
fn every_unknown_path_gets_the_page_with_its_content_policy() {
    let helper = Helper::start();
    for path in [
        "/",
        "/chats/one",
        "/index.html",
        "/../secret.txt",
        "/%2e%2e/secret.txt",
    ] {
        let reply = helper.get(path, &[]);
        assert_eq!((reply.status, reply.body.as_str()), (200, PAGE), "{path}");
        let policy = reply.header("content-security-policy").unwrap();
        assert!(policy.contains("script-src 'self' 'sha256-"), "{policy}");
        assert_eq!(reply.header("cache-control"), Some("no-cache"));
    }

    let script = helper.get("/_app/immutable/start.js", &[]);
    assert_eq!(
        script.header("content-security-policy"),
        Some("default-src 'none'; frame-ancestors 'none'")
    );
    assert_eq!((script.status, script.body.as_str()), (200, "start()"));
    assert!(
        script
            .header("content-type")
            .unwrap()
            .contains("javascript")
    );
    assert!(
        script
            .header("cache-control")
            .unwrap()
            .contains("immutable")
    );
}

#[test]
fn a_file_of_another_build_is_not_found() {
    let helper = Helper::start();
    for path in ["/_app/immutable/none.css", "/_app/immutable/start.js/none"] {
        let reply = helper.get(path, &[]);
        assert_eq!(reply.status, 404, "{path}");
        assert_eq!(reply.header("cache-control"), Some("no-store"), "{path}");
    }
}

#[test]
fn another_way_to_write_the_page_s_path_does_not_lose_the_content_policy() {
    let helper = Helper::start();
    for path in [
        "/%69ndex.html",
        "//index.html",
        "/./index.html",
        "/index.html/",
        "/_app/../index.html",
        "/_app/%2e%2e/index.html",
    ] {
        let reply = helper.get(path, &[]);
        let policy = reply.header("content-security-policy").unwrap_or("none");
        assert!(
            policy.contains("frame-ancestors 'none'"),
            "{path}: {policy}"
        );
    }
}

#[test]
fn hello_comes_first_and_in_the_right_version() {
    let helper = Helper::start();
    let SignIn { cookie, .. } = helper.sign_in();
    let origin = helper.origin();
    let connect = || {
        helper
            .try_connect(&[("cookie", &cookie), ("origin", &origin)])
            .unwrap()
    };

    let mut wrong_version = connect();
    let reply = wrong_version.ask("hello", json!({ "api_version": API_VERSION + 1 }));
    assert_eq!(reply["error"]["data"]["code"], "wrong_version");
    let text = reply["error"]["message"].as_str().unwrap();
    for version in [API_VERSION, API_VERSION + 1] {
        assert!(text.contains(&format!("version {version}")), "{text}");
    }
    assert_eq!(wrong_version.next(), None);

    let mut no_hello = connect();
    let reply = no_hello.ask("chats.list", json!({}));
    assert_eq!(reply["error"]["data"]["code"], "hello_first");
    assert_eq!(no_hello.next(), None);
}

#[test]
fn the_run_id_changes_only_when_the_helper_restarts() {
    let mut helper = Helper::start();
    let sign_in = helper.sign_in();
    let run_id = |helper: &Helper| {
        let headers = [
            ("cookie", sign_in.cookie.as_str()),
            ("origin", &helper.origin()),
        ];
        let mut client = helper.try_connect(&headers).unwrap();
        client.result("hello", sign_in.hello())["run_id"].clone()
    };

    let first = run_id(&helper);
    assert!(first.as_str().is_some_and(|id| !id.is_empty()));
    assert_eq!(run_id(&helper), first);
    helper.restart();
    assert_ne!(run_id(&helper), first);
}

#[test]
fn hello_names_the_methods_that_the_helper_answers() {
    let helper = Helper::start();
    let sign_in = helper.sign_in();
    let headers = [
        ("cookie", sign_in.cookie.as_str()),
        ("origin", &helper.origin()),
    ];
    let mut client = helper.try_connect(&headers).unwrap();
    let hello = client.result("hello", sign_in.hello());
    let methods = hello["methods"].as_array().unwrap().clone();
    assert!(methods.contains(&json!("chat.start")));
    for method in methods {
        let reply = client.ask(method.as_str().unwrap(), json!({ "no": "such parameter" }));
        assert_eq!(reply["error"]["data"]["code"], "bad_params", "{method}");
    }
}

#[test]
fn a_bad_request_gets_an_error_and_the_socket_stays_open() {
    let helper = Helper::start();
    let mut client = helper.connect();
    for (method, params, code) in [
        ("chats.delete", json!({}), "unknown_method"),
        ("chats.list", json!({ "limit": 0 }), "bad_params"),
        ("chats.list", json!({ "limit": 201 }), "bad_params"),
        ("chats.list", json!({ "page": 2 }), "bad_params"),
        ("chats.list", json!({ "after": "c1" }), "bad_params"),
        ("chat.history", json!({}), "bad_params"),
        ("chat.history", json!({ "chat_id": "none" }), "unknown_chat"),
    ] {
        let reply = client.ask(method, params);
        assert_eq!(reply["error"]["data"]["code"], code, "{method}");
    }

    client.socket.send(Message::text("not JSON")).unwrap();
    let reply = client.next().unwrap();
    assert_eq!(reply["error"]["data"]["code"], "bad_request");
    assert_eq!(reply["id"], Value::Null);
    client.result("chats.list", Value::Null);
}

#[test]
fn history_comes_newest_first_and_pages_back_to_the_start() {
    let helper = Helper::start();
    write_chat(&helper);
    let messages: Vec<Value> = (1..=120)
        .map(|position| message(&format!("m{position}"), position, "Done."))
        .collect();
    helper.write(&messages);
    let mut client = helper.connect();

    let mut walked = Vec::new();
    let mut before = Value::Null;
    loop {
        let params = json!({ "chat_id": "chat", "before": before });
        let page = client.result("chat.history", params);
        let mut rows = ids(&page["rows"]);
        assert_eq!(rows.split_off(rows.len() - 2), ["segment", "turn"]);
        walked.push(rows);
        before = page["before"].clone();
        if before.is_null() {
            break;
        }
    }

    let sizes: Vec<usize> = walked.iter().map(Vec::len).collect();
    assert_eq!(sizes, [50, 50, 20]);
    let expected: Vec<String> = (1..=120).rev().map(|number| format!("m{number}")).collect();
    assert_eq!(walked.concat(), expected);
}

#[test]
fn changes_since_a_number_are_the_rows_written_after_it() {
    let helper = Helper::start();
    let before = write_chat(&helper);
    helper.write(&[message("m1", 1, "One")]);
    let last = helper.write(&[message("m2", 2, "Two"), message("m3", 3, "Three")]);
    let mut client = helper.connect();

    let page = client.result("changes.since", json!({ "change": before }));
    assert_eq!(ids(&page["rows"]), ["m1", "m2", "m3"]);
    assert_eq!(
        (&page["change"], &page["more"]),
        (&json!(last), &json!(false))
    );

    let nothing = client.result("changes.since", json!({ "change": page["change"] }));
    assert_eq!(
        (ids(&nothing["rows"]), &nothing["change"]),
        (vec![], &json!(last))
    );

    let first_page = client.result("changes.since", json!({ "change": before, "limit": 1 }));
    assert_eq!(ids(&first_page["rows"]), ["m1"]);
    assert_eq!(first_page["more"], true);
}

#[test]
fn the_layout_is_one_row_that_every_client_gets_before_the_reply() {
    let mut helper = Helper::start();
    let mut client = helper.connect();
    assert_eq!(
        client.result("layout.get", json!({})),
        json!({ "layout": null })
    );

    let dock = |panels: Value| json!({ "is_open": true, "panels": panels, "width": 320 });
    let layout = |hidden: Value| {
        let docks = json!({ "left": dock(json!(["chats"])), "right": dock(json!(["usage", "a new one"])), "bottom": dock(json!([])) });
        json!({ "docks": docks, "folded": [], "hidden": hidden, "projects": ["garden"], "artefact_width": 900 })
    };
    for hidden in [json!([]), json!(["usage"])] {
        let params = json!({ "layout": layout(hidden.clone()) });
        let (reply, rows) = client.ask_and_hear("layout.set", params);
        assert_eq!(reply["result"], json!({}));
        assert_eq!(rows.len(), 1);
        assert_eq!(
            (&rows[0]["table"], &rows[0]["row"]["id"]),
            (&json!("layout"), &json!("layout"))
        );
        assert_eq!(rows[0]["row"]["layout"], layout(hidden));
    }
    let broken = client.ask(
        "layout.set",
        json!({ "layout": { "docks": {}, "folded": [], "hidden": [] } }),
    );
    assert_eq!(broken["error"]["data"]["code"], "bad_params");

    helper.restart();
    let kept = helper.connect().result("layout.get", json!({}));
    assert_eq!(kept["layout"]["layout"], layout(json!(["usage"])));
}

#[test]
fn a_search_names_the_chat_and_the_message_and_shows_the_words_around_the_match() {
    let helper = Helper::start();
    write_chat(&helper);
    let mut finished = message("m1", 3, "Turn the compost first");
    finished["fields"]["final"] = json!(true);
    helper.write(&[finished, message("m2", 4, "The compost that is still")]);
    let mut client = helper.connect();

    let found = client.result("search.find", json!({ "text": "compost" }));
    let snippet = json!([
        { "text": "Turn the ", "is_match": false },
        { "text": "compost", "is_match": true },
        { "text": " first", "is_match": false },
    ]);
    let hit = json!({
        "message_id": "m1", "position": 3, "role": "agent", "agent": "claude", "subagent_id": null, "at": 1,
        "snippet": snippet,
    });
    let result = json!({ "chat_id": "chat", "count": 1, "hit": hit });
    assert_eq!(found, json!({ "results": [result], "total": 1 }));
    for filter in [
        json!({ "agent": "codex" }),
        json!({ "project_id": "gone" }),
        json!({ "since": 2 }),
    ] {
        let mut params = filter;
        params["text"] = json!("compost");
        let none = client.result("search.find", params);
        assert_eq!(none, json!({ "results": [], "total": 0 }));
    }
    let refused = client.ask("search.find", json!({ "text": "compost", "limit": 0 }));
    assert_eq!(refused["error"]["data"]["code"], "bad_params");
}

/// A client that was away while a chat was rebuilt. The rebuild's rows come before the chat's new generation,
/// so dropping the chat's rows alone would lose them.
#[test]
fn a_client_holds_the_new_rows_of_a_chat_that_was_rebuilt_while_it_was_away() {
    let helper = Helper::start();
    write_chat(&helper);
    let before = helper.write(&[message("m1", 1, "Old")]);
    // The rebuild makes no row for the second message.
    let mut held = HashMap::from([
        ("m1".to_string(), json!("Old")),
        ("m2".to_string(), json!("Old")),
    ]);
    helper.write(&[message("m1", 1, "New")]);
    helper.write(&[message("m3", 2, "New")]);
    helper.write(&[json!({ "table": "chat", "id": "chat", "fields": { "generation": 1 } })]);

    let mut client = helper.connect();
    let page = client.result("changes.since", json!({ "change": before }));
    assert_eq!(ids(&page["rows"]), ["m1", "m3", "chat"]);
    let mut hold = |rows: &Value| {
        for row in rows.as_array().unwrap() {
            if row["table"] == "message" {
                let id = row["row"]["id"].as_str().unwrap();
                held.insert(id.to_string(), row["row"]["text"].clone());
            } else if row["table"] == "chat" && row["row"]["generation"] == 1 {
                held.clear();
            }
        }
    };
    hold(&page["rows"]);
    let history = client.result("chat.history", json!({ "chat_id": "chat" }));
    hold(&history["rows"]);

    let expected = HashMap::from([
        ("m1".to_string(), json!("New")),
        ("m3".to_string(), json!("New")),
    ]);
    assert_eq!(held, expected);
}

#[test]
fn the_chat_list_pages_through_more_chats_than_a_page_holds() {
    let helper = Helper::start();
    for number in 0..70 {
        // The clock runs backwards.
        helper.write(&[chat(&format!("c{number}"), 100 - number)]);
    }
    let mut client = helper.connect();

    let first = client.result("chats.list", json!({}));
    let second = client.result("chats.list", json!({ "after": first["next"] }));

    let listed: Vec<String> = [&first, &second]
        .iter()
        .flat_map(|page| ids(&page["rows"]))
        .collect();
    let expected: Vec<String> = (0..70).rev().map(|number| format!("c{number}")).collect();
    assert_eq!(listed, expected);
    assert_eq!(first["rows"].as_array().unwrap().len(), 50);
    assert_eq!(second["next"], Value::Null);
}

#[test]
fn a_connected_client_gets_changes_a_gone_chat_and_a_heartbeat() {
    let helper = Helper::start();
    write_chat(&helper);
    let mut client = helper.connect();

    let change = helper.write(&[message("m1", 1, "Hello")]);
    let changed = client.next_with_method("changed");
    assert_eq!(changed["params"]["change"], change);
    assert_eq!(changed["params"]["rows"][0]["table"], "message");
    assert_eq!(changed["params"]["rows"][0]["row"]["text"], "Hello");
    assert_eq!(changed["params"]["rows"][0]["row"]["change"], change);

    helper.write(&[json!({ "table": "chat", "id": "chat", "fields": { "generation": 1 } })]);
    let gone = client.next_with_method("gone");
    assert_eq!(gone["params"]["chat_id"], "chat");
    client.next_with_method("changed");

    client.next_with_method("heartbeat");
}

#[test]
fn a_client_that_falls_behind_is_told_and_catches_up() {
    let helper = Helper::start();
    write_chat(&helper);
    let mut client = helper.connect();

    // Large rows fill the connection of a client that is not reading. The small ones then overflow its queue.
    let large = "a".repeat(250_000);
    for number in 1..=60 {
        helper.write(&[message("large", 1, &format!("{number} {large}"))]);
    }
    let mut last_write = 0;
    for number in 1..=400 {
        last_write = helper.write(&[message(&format!("m{number}"), number + 1, "Done.")]);
    }

    let mut held = 0;
    loop {
        let event = client.next().unwrap();
        match event["method"].as_str() {
            Some("changed") => {
                held = event["params"]["change"].as_i64().unwrap();
                assert!(
                    held < last_write,
                    "the client was never told it fell behind"
                );
            }
            Some("behind") => break,
            _ => {}
        }
    }
    let mut caught_up = Vec::new();
    loop {
        let page = client.result("changes.since", json!({ "change": held }));
        caught_up.extend(ids(&page["rows"]));
        held = page["change"].as_i64().unwrap();
        if page["more"] == false {
            break;
        }
    }
    assert_eq!(held, last_write);
    assert!(caught_up.contains(&"m1".to_string()));
    assert!(caught_up.contains(&"m400".to_string()));
}
