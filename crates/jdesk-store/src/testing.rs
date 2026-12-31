//! Made-up rows for the tests of this crate.

use jdesk_core::record::{Patch, Table};
use serde_json::{Value, json};

use crate::DataFolder;

pub fn folder(parent: &tempfile::TempDir) -> DataFolder {
    DataFolder::open(&parent.path().join("jdesk_test")).unwrap()
}

pub fn patch(table: Table, id: &str, fields: Value) -> Patch {
    let Value::Object(fields) = fields else {
        panic!("the fields are not an object: {fields}");
    };
    Patch {
        table,
        id: id.to_string(),
        fields,
    }
}

pub fn chat(id: &str, last_activity_at: i64) -> Patch {
    let fields = json!({
        "folder": "/work/lists",
        "origin": "jdesk",
        "created_at": 1,
        "last_activity_at": last_activity_at,
    });
    patch(Table::Chat, id, fields)
}

pub fn segment(id: &str, chat_id: &str, position: i64) -> Patch {
    let fields = json!({
        "chat_id": chat_id,
        "position": position,
        "agent": "claude",
        "source": "live",
        "started_at": 1,
    });
    patch(Table::Segment, id, fields)
}

pub fn turn(id: &str, segment_id: &str, position: i64) -> Patch {
    let fields = json!({
        "segment_id": segment_id,
        "position": position,
        "kind": "prompt",
        "status": "running",
        "started_at": 1,
    });
    patch(Table::Turn, id, fields)
}

pub fn message(id: &str, chat_id: &str, turn_id: &str, position: i64) -> Patch {
    let fields = json!({
        "chat_id": chat_id,
        "turn_id": turn_id,
        "position": position,
        "role": "agent",
        "text": "Done.",
    });
    patch(Table::Message, id, fields)
}

pub fn tool_call(id: &str, chat_id: &str, turn_id: &str, position: i64) -> Patch {
    let fields = json!({
        "chat_id": chat_id,
        "turn_id": turn_id,
        "position": position,
        "agent_tool_id": "call",
        "title": "Read a file",
        "started_at": 1,
    });
    patch(Table::ToolCall, id, fields)
}

pub fn approval(id: &str, chat_id: &str, turn_id: &str, position: i64) -> Patch {
    let fields = json!({
        "chat_id": chat_id,
        "turn_id": turn_id,
        "position": position,
        "request_id": 7,
        "options": [{ "id": "allow", "name": "Allow" }],
        "asked_at": 1,
    });
    patch(Table::Approval, id, fields)
}

pub fn queued_prompt(id: &str, chat_id: &str, position: i64) -> Patch {
    let fields = json!({
        "chat_id": chat_id,
        "position": position,
        "text": "Sort the list.",
        "created_at": 1,
    });
    patch(Table::QueuedPrompt, id, fields)
}

pub fn summary(id: &str, chat_id: &str) -> Patch {
    let fields = json!({
        "chat_id": chat_id,
        "agent": "claude",
        "raw": "## Done\nThe list.",
        "written_at": 1,
    });
    patch(Table::Summary, id, fields)
}
