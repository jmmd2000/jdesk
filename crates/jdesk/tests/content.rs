//! Files that go with a prompt: the upload, the route that gives a file back, and what the agent gets.

// The lint allows `unwrap` in tests, but it can't tell that the helper functions here are test code.
#![allow(clippy::unwrap_used)]

#[path = "common/agent.rs"]
mod agent;
#[path = "common/browser.rs"]
mod browser;
mod common;

use agent::{Desk, edits, ends, rows_of};
use browser::{HTTPReply, SignIn, send};
use serde_json::{Value, json};

const IMAGE: &[u8] = b"\x89PNG\r\n\x1a\nmade up";
/// A page that would run a script, and a name that would lead out of a folder.
const PAGE: &[u8] = b"<script>alert(1)</script>";
const HOSTILE_NAME: &str = "../../<img src=x>\".html";

fn hash(reply: &HTTPReply) -> String {
    assert_eq!(reply.status, 200, "{}", reply.body);
    let body: Value = serde_json::from_str(&reply.body).unwrap();
    body["hash"].as_str().unwrap().to_string()
}

fn get(desk: &Desk, sign_in: &SignIn, hash: &str) -> HTTPReply {
    let path = format!("/content/{hash}");
    desk.helper.get(&path, &[("Cookie", &sign_in.cookie)])
}

#[test]
fn an_upload_comes_back_with_a_type_that_can_not_run() {
    let desk = Desk::open();
    let sign_in = desk.helper.sign_in();
    for (bytes, content_type) in [(IMAGE, "image/png"), (PAGE, "application/octet-stream")] {
        let hash = hash(&desk.helper.upload(&sign_in, bytes));
        let reply = get(&desk, &sign_in, &hash);
        assert_eq!((reply.status, reply.bytes.as_slice()), (200, bytes));
        assert_eq!(reply.header("content-type"), Some(content_type));
        assert_eq!(reply.header("x-content-type-options"), Some("nosniff"));
        let policy = reply.header("content-security-policy").unwrap();
        assert!(policy.contains("default-src 'none'"), "{policy}");
        let not_signed_in = desk.helper.get(&format!("/content/{hash}"), &[]);
        assert_eq!(not_signed_in.status, 401);
    }
    for path in ["0".repeat(64), "..%2f..%2fjdesk.sqlite".to_string()] {
        assert_eq!(get(&desk, &sign_in, &path).status, 404, "{path}");
    }
    desk.close();
}

#[test]
fn an_upload_of_the_wrong_kind_or_size_is_refused() {
    let desk = Desk::open();
    let sign_in = desk.helper.sign_in();
    let mut image = IMAGE.to_vec();
    image.resize(5 * 1024 * 1024 + 1, 0);
    for (bytes, status) in [
        (b"PK\x03\x04\0".to_vec(), 415),
        (vec![b'a'; 256 * 1024 + 1], 413),
        (image, 413),
        (Vec::new(), 400),
    ] {
        assert_eq!(desk.helper.upload(&sign_in, &bytes).status, status);
    }
    desk.close();
}

#[test]
fn an_upload_needs_the_cookie_the_page_secret_and_the_origin() {
    let desk = Desk::open();
    let SignIn {
        cookie,
        page_secret,
    } = desk.helper.sign_in();
    let other = desk.helper.sign_in();
    let origin = desk.helper.origin();
    let cookie = ("Cookie", cookie.as_str());
    let origin = ("Origin", origin.as_str());
    let secret = ("X-Page-Secret", page_secret.as_str());
    let upload = |headers: &[(&str, &str)]| {
        send(desk.helper.port, "POST", "/content", headers, Some(b"text")).status
    };
    assert_eq!(upload(&[cookie, origin, secret]), 200);
    assert_eq!(upload(&[cookie, origin]), 401);
    assert_eq!(upload(&[origin, secret]), 401);
    let others_secret = ("X-Page-Secret", other.page_secret.as_str());
    assert_eq!(upload(&[cookie, origin, others_secret]), 401);
    assert_eq!(upload(&[cookie, secret]), 403);
    let other_page = ("Origin", "http://127.0.0.1:3000");
    assert_eq!(upload(&[cookie, other_page, secret]), 403);
    desk.close();
}

#[test]
fn a_prompt_takes_its_attachments_to_the_agent() {
    let mut desk = Desk::open();
    let sign_in = desk.helper.sign_in();
    let image = hash(&desk.helper.upload(&sign_in, IMAGE));
    let page = hash(&desk.helper.upload(&sign_in, PAGE));
    // What the client says of the type and the size is not taken from it.
    let attachments = json!([
        { "hash": image, "name": "lamp.png", "mime_type": "text/html", "size": 1 },
        { "hash": page, "name": HOSTILE_NAME, "mime_type": "text/html", "size": 1 },
    ]);
    let script = json!({ "prompts": { "Look": [ends()], "": [ends()] } });
    let id = desk.start_chat(&script, "Look");
    desk.wait_for_state(&id, "idle");
    // No text is needed beside an attachment.
    let params = json!({ "chat_id": id, "text": "", "attachments": attachments });
    desk.client.result("chat.prompt", params);
    desk.wait_until(|desk| desk.statuses(&id) == ["ended", "ended"]);

    let kept = desk.rows(&id, "message")[1]["attachments"].clone();
    let expected = json!([
        { "hash": image, "name": "lamp.png", "mime_type": "image/png", "size": IMAGE.len() },
        { "hash": page, "name": HOSTILE_NAME, "mime_type": "text/plain", "size": PAGE.len() },
    ]);
    assert_eq!(kept, expected);
    for sent in [
        r#""type":"image","mimeType":"image/png","data":"iVBORw0KGgptYWRlIHVw""#,
        r#""uri":"attachment:///..%2F..%2F%3Cimg%20src%3Dx%3E%22.html","mimeType":"text/plain","text":"<script>"#,
    ] {
        assert!(desk.trace_has(&id, "to_agent", sent), "{sent}");
    }
    desk.close();
}

#[test]
fn an_attachment_that_is_not_there_refuses_the_prompt_and_saves_nothing() {
    let mut desk = Desk::open();
    let attachment =
        json!({ "hash": "0".repeat(64), "name": "a", "mime_type": "text/plain", "size": 1 });
    let folder = desk.folder("work", &json!({ "prompts": { "Look": [ends()] } }));
    let params =
        json!({ "folder": folder, "agent": "claude", "text": "Look", "attachments": [attachment] });
    let refused = desk.client.ask("chat.start", params);
    assert_eq!(refused["error"]["data"]["code"], "content_missing");
    let list = desk.client.result("chats.list", json!({}));
    assert_eq!(list["rows"], json!([]));
    desk.close();
}

#[test]
fn the_changes_of_a_chat_are_the_edits_that_went_through() {
    let mut desk = Desk::open();
    let sign_in = desk.helper.sign_in();
    let mut steps = Vec::new();
    steps.extend(edits(
        "t-1",
        "/work/new.txt",
        Value::Null,
        "one\ntwo\n",
        "completed",
    ));
    steps.extend(edits(
        "t-2",
        "/work/refused.txt",
        json!("a\n"),
        "b\n",
        "failed",
    ));
    steps.extend(edits(
        "t-3",
        "/work/list.txt",
        json!("a\nb\n"),
        "a\nc\nd\n",
        "completed",
    ));
    // A change that the agent never finished.
    steps.push(edits("t-4", "/work/later.txt", json!("a\n"), "b\n", "none").remove(0));
    steps.push(ends());
    let id = desk.start_chat(&json!({ "prompts": { "Edit": steps } }), "Edit");
    desk.wait_until(|desk| desk.statuses(&id) == ["ended"]);

    let changes = desk.client.result("chat.changes", json!({ "chat_id": id }));
    assert!(changes["change"].is_i64());
    assert_eq!(rows_of(&changes, "segment").len(), 1);
    assert_eq!(rows_of(&changes, "turn").len(), 1);
    let calls = rows_of(&changes, "tool_call");
    let expected = [
        ("/work/new.txt", 2, 0, "@@ -0,0 +1,2 @@\n+one\n+two\n"),
        ("/work/list.txt", 2, 1, "@@ -1,2 +1,3 @@\n a\n-b\n+c\n+d\n"),
    ];
    assert_eq!(calls.len(), expected.len());
    for (call, (path, added, removed, text)) in calls.iter().zip(expected) {
        let diff = &call["diffs"][0];
        assert_eq!(diff["path"], path);
        assert_eq!(
            (&diff["added"], &diff["removed"]),
            (&json!(added), &json!(removed))
        );
        let file = get(&desk, &sign_in, diff["diff_hash"].as_str().unwrap());
        assert_eq!(file.body, text);
        assert_eq!(call["subagent_title"], Value::Null);
    }
    desk.close();
}
