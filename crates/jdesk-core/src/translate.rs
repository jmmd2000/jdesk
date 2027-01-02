//! Reads the standard messages of ACP from the raw JSON.
//!
//! Each known field is taken out of the message. What is left goes in the row's `extra`, so a field that is unknown,
//! or that holds the wrong type, is kept and never fails.

use std::borrow::Cow;
use std::sync::LazyLock;

use regex::Regex;
use serde_json::{Map, Value, json};

use crate::agent::Translated;
use crate::change::{
    Change, Image, MessagePiece, NewRequest, PromptEnd, RequestKind, SubagentChange,
    ToolCallChange, UsageChange, WholeDiff,
};
use crate::introduction::without_introduction;
use crate::line::{RawLine, SentRequests};
use crate::options::{ChosenOptions, chosen_options, session_options, slash_commands};
use crate::quota::read_meters;
use crate::record::Role;

type Fields = Map<String, Value>;

pub fn translate_standard(line: &RawLine, sent: &SentRequests) -> Translated {
    let Value::Object(mut message) = line.message.clone() else {
        return Translated::Nothing;
    };
    let method = take_text(&mut message, "method");
    let id = message.remove("id");
    match (method.as_deref(), id) {
        (Some("session/update"), _) => {
            Translated::Update(read_update(take_object(&mut message, "params")))
        }
        (Some("quota/status_update"), _) => match read_meters(&message["params"]) {
            meters if meters.is_empty() => Translated::Nothing,
            meters => Translated::Update(vec![Change::Quota(meters)]),
        },
        (Some("session/request_permission"), Some(id)) => Translated::Request(Box::new(
            read_approval(id, take_object(&mut message, "params")),
        )),
        (Some("elicitation/create"), Some(id)) => Translated::Request(Box::new(read_question(
            id,
            take_object(&mut message, "params"),
        ))),
        (None, Some(id)) => read_reply(sent.method(&id), message),
        _ => Translated::Nothing,
    }
}

fn read_reply(method: Option<&str>, mut message: Fields) -> Translated {
    match method {
        Some("session/prompt") => Translated::PromptEnded {
            changes: Vec::new(),
            end: read_prompt_end(message),
        },
        Some(
            "session/new"
            | "session/resume"
            | "session/load"
            | "session/fork"
            | "session/set_config_option",
        ) => match take_object(&mut message, "result").remove("configOptions") {
            Some(config) => Translated::Update(read_options(&config)),
            None => Translated::Nothing,
        },
        _ => Translated::Nothing,
    }
}

fn read_prompt_end(mut message: Fields) -> PromptEnd {
    if let Some(error) = message.remove("error") {
        return PromptEnd {
            error: Some(error_text(&error)),
            extra: Map::from_iter([("error".to_string(), error)]),
            ..PromptEnd::default()
        };
    }
    let mut result = take_object(&mut message, "result");
    PromptEnd {
        stop_reason: take_text(&mut result, "stopReason"),
        error: None,
        tokens: take_present(&mut result, "usage"),
        extra: result,
    }
}

/// A JSON-RPC error's message, with the detail that some agents put in `data`.
pub fn error_text(error: &Value) -> String {
    let message = error["message"].as_str().unwrap_or("Unknown error");
    let detail = error["data"]
        .as_str()
        .or_else(|| error["data"]["message"].as_str());
    match detail {
        Some(detail) => format!("{message}: {detail}"),
        None => message.to_string(),
    }
}

fn read_update(mut params: Fields) -> Vec<Change> {
    let session_id = take_text(&mut params, "sessionId").unwrap_or_default();
    let mut fields = take_object(&mut params, "update");
    for (name, value) in params {
        fields.entry(name).or_insert(value);
    }
    let kind = take_text(&mut fields, "sessionUpdate").unwrap_or_else(|| "unnamed".to_string());

    match kind.as_str() {
        "user_message_chunk" => read_prompt_piece(read_message(session_id, Role::User, fields)),
        "agent_message_chunk" => vec![read_message(session_id, Role::Agent, fields)],
        "agent_thought_chunk" => vec![read_message(session_id, Role::Thought, fields)],
        "tool_call" | "tool_call_update" if has_text(&fields, "toolCallId") => {
            let starts_call = kind == "tool_call";
            vec![Change::ToolCall(read_tool_call(
                session_id,
                starts_call,
                fields,
            ))]
        }
        "subagent_update" if has_text(&fields, "sessionId") => vec![read_subagent(fields)],
        "usage_update" => vec![read_usage(session_id, fields)],
        "plan" => with_rest(
            fields.remove("entries").map(Change::Plan),
            Change::TurnExtra,
            fields,
        ),
        "available_commands_update" => with_rest(
            fields
                .remove("availableCommands")
                .map(|commands| Change::Commands(slash_commands(&commands))),
            Change::SegmentExtra,
            fields,
        ),
        "config_option_update" => with_rest(
            fields
                .remove("configOptions")
                .into_iter()
                .flat_map(|config| read_options(&config)),
            Change::SegmentExtra,
            fields,
        ),
        "session_info_update" => with_rest(read_title(&mut fields), Change::SegmentExtra, fields),
        "current_mode_update" => with_rest(
            take_text(&mut fields, "currentModeId").map(|mode| {
                Change::Chosen(ChosenOptions {
                    mode: Some(mode),
                    ..ChosenOptions::default()
                })
            }),
            Change::SegmentExtra,
            fields,
        ),
        _ => vec![Change::Unknown { kind, fields }],
    }
}

/// The changes a known field makes, and the change that keeps the fields left over.
fn with_rest(
    changes: impl IntoIterator<Item = Change>,
    keep: fn(Fields) -> Change,
    rest: Fields,
) -> Vec<Change> {
    let rest = (!rest.is_empty()).then(|| keep(rest));
    changes.into_iter().chain(rest).collect()
}

/// What a session offers, and what is chosen in it.
fn read_options(config: &Value) -> Vec<Change> {
    vec![
        Change::Options(session_options(config)),
        Change::Chosen(chosen_options(config)),
    ]
}

/// A title that is there and `null` clears the one before.
fn read_title(fields: &mut Fields) -> Option<Change> {
    match fields.get("title")? {
        Value::Null => {
            fields.remove("title");
            Some(Change::Title(None))
        }
        _ => take_text(fields, "title").map(|title| Change::Title(Some(title))),
    }
}

/// Leaves out what the helper put in front of the user's own words.
fn read_prompt_piece(change: Change) -> Vec<Change> {
    let Change::Message(mut piece) = change else {
        return vec![change];
    };
    let Some(text) = without_introduction(&piece.text) else {
        return Vec::new();
    };
    piece.text = text.to_string();
    vec![Change::Message(piece)]
}

fn read_message(session_id: String, role: Role, mut fields: Fields) -> Change {
    let mut piece = MessagePiece {
        session_id,
        role,
        agent_message_id: take_text(&mut fields, "messageId"),
        text: String::new(),
        image: None,
        other_content: None,
        extra: Map::new(),
    };
    match fields.remove("content").map(read_block) {
        Some(Block::Text(text)) => piece.text = text,
        Some(Block::Image(image)) => piece.image = Some(image),
        Some(Block::Other(content)) => piece.other_content = Some(content),
        None => {}
    }
    piece.extra = fields;
    Change::Message(piece)
}

/// One block of content, as messages and tool calls carry it.
enum Block {
    Text(String),
    Image(Image),
    Other(Value),
}

fn read_block(block: Value) -> Block {
    match block["type"].as_str() {
        Some("text") if block["text"].is_string() => {
            Block::Text(block["text"].as_str().unwrap_or_default().to_string())
        }
        Some("image") if block["data"].is_string() => Block::Image(Image {
            base64: block["data"].as_str().unwrap_or_default().to_string(),
        }),
        _ => Block::Other(block),
    }
}

fn read_tool_call(session_id: String, starts_call: bool, mut fields: Fields) -> ToolCallChange {
    let mut change = ToolCallChange {
        session_id,
        agent_tool_id: take_text(&mut fields, "toolCallId").unwrap_or_default(),
        starts_call,
        kind: take_text(&mut fields, "kind"),
        title: take_text(&mut fields, "title"),
        status: take_text(&mut fields, "status"),
        locations: read_locations(&mut fields),
        command: fields.get("rawInput").and_then(read_command),
        input: fields.remove("rawInput").and_then(whole_text),
        ..ToolCallChange::default()
    };
    if let Some(content) = take_list(&mut fields, "content") {
        read_tool_content(content, &mut change, &mut fields);
        note_first_lines(&mut change, &fields);
    }
    // Agents often send the output twice: as content to show, and raw.
    if change.output.is_none() {
        change.output = fields.remove("rawOutput").and_then(whole_text);
    }
    change.extra = fields;
    change
}

/// Sorts a tool call's content into text, images and diffs. Anything else stays in `fields`.
fn read_tool_content(content: Vec<Value>, change: &mut ToolCallChange, fields: &mut Fields) {
    let mut texts = Vec::new();
    let mut diffs = Vec::new();
    let mut others = Vec::new();
    for mut item in content {
        match item["type"].as_str() {
            Some("content") => match read_block(item["content"].take()) {
                Block::Text(text) => texts.push(text),
                Block::Image(image) => change.images.push(image),
                Block::Other(block) => others.push(json!({ "type": "content", "content": block })),
            },
            Some("diff") if item["path"].is_string() => {
                diffs.push(WholeDiff {
                    path: item["path"].as_str().unwrap_or_default().to_string(),
                    first_line: None,
                    old_text: item["oldText"].as_str().map(str::to_string),
                    new_text: item["newText"].as_str().map(str::to_string),
                });
                if item.get("_meta").is_some() {
                    others.push(
                        json!({ "type": "diff", "path": item["path"], "_meta": item["_meta"] }),
                    );
                }
            }
            _ => others.push(item),
        }
    }
    // The last update of an edit often carries only a line of text. The diff it had before still stands.
    change.output = (!texts.is_empty()).then(|| texts.join("\n"));
    change.diffs = (!diffs.is_empty()).then_some(diffs);
    if !others.is_empty() {
        fields.insert("content".to_string(), Value::Array(others));
    }
}

/// An agent that sends a change in parts gives the place of each part in a list of its own, in the same order.
fn note_first_lines(change: &mut ToolCallChange, fields: &Fields) {
    let Some(diffs) = &mut change.diffs else {
        return;
    };
    let places = fields.get("locations").and_then(Value::as_array);
    let Some(places) = places.filter(|places| places.len() == diffs.len()) else {
        return;
    };
    for (diff, place) in diffs.iter_mut().zip(places) {
        if place["path"] == *diff.path {
            diff.first_line = place["line"].as_i64().filter(|line| *line > 0);
        }
    }
}

/// The paths of a tool call's locations. The list also stays in `fields` when it holds more than paths.
fn read_locations(fields: &mut Fields) -> Option<Vec<String>> {
    let locations = fields.get("locations")?.as_array()?;
    let mut paths = Vec::new();
    for location in locations {
        paths.push(location["path"].as_str()?.to_string());
    }
    let only_paths = locations
        .iter()
        .all(|location| location.as_object().is_some_and(|fields| fields.len() == 1));
    if only_paths {
        fields.remove("locations");
    }
    Some(paths)
}

/// The command in a tool's raw input. Agents send it as text or as a list of arguments, under `command`.
pub fn read_command(input: &Value) -> Option<String> {
    match &input["command"] {
        Value::String(command) => Some(command.clone()),
        Value::Array(parts) => {
            let parts: Option<Vec<&str>> = parts.iter().map(Value::as_str).collect();
            parts.map(|parts| command_text(&parts))
        }
        _ => None,
    }
}

/// Removes terminal escapes before the text is redacted or copied.
pub fn strip_terminal_codes(text: &str) -> Cow<'_, str> {
    static ESCAPES: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"\x1b\[[0-?]*[ -/]*[@-~]|\x1b\][^\x07\x1b]*(?:\x07|\x1b\\|\z)|\x1b[PX^_][^\x1b]*(?:\x1b\\|\z)|\x1b[ -/]*[@-Z\\-_]")
            .expect("the terminal escape pattern is fixed")
    });
    let plain = ESCAPES.replace_all(text, "");
    let keep = |character: char| !character.is_control() || matches!(character, '\r' | '\n' | '\t');
    if plain.chars().all(keep) {
        return plain;
    }
    Cow::Owned(plain.chars().filter(|character| keep(*character)).collect())
}

/// A list of arguments as one line, with quotes around each one that needs them.
pub fn command_text(parts: &[&str]) -> String {
    let is_plain =
        |character: char| character.is_alphanumeric() || "_-./:=@%+,~".contains(character);
    let quoted: Vec<String> = parts
        .iter()
        .map(
            |part| match !part.is_empty() && part.chars().all(is_plain) {
                true => part.to_string(),
                false => format!("'{}'", part.replace('\'', "'\\''")),
            },
        )
        .collect();
    quoted.join(" ")
}

/// A tool's raw input or output as text. `None` when it holds nothing.
fn whole_text(value: Value) -> Option<String> {
    match value {
        Value::Null => None,
        Value::String(text) => Some(text),
        Value::Object(fields) if fields.is_empty() => None,
        other => Some(other.to_string()),
    }
}

fn read_subagent(mut fields: Fields) -> Change {
    let mut state = take_object(&mut fields, "state");
    let change = SubagentChange {
        agent_session_id: take_text(&mut fields, "sessionId").unwrap_or_default(),
        agent_tool_id: None,
        title: take_text(&mut fields, "title"),
        kind: take_text(&mut fields, "description"),
        state: take_text(&mut state, "state"),
        stop_reason: take_text(&mut state, "stopReason"),
        extra: Map::new(),
    };
    if !state.is_empty() {
        fields.insert("state".to_string(), Value::Object(state));
    }
    Change::Subagent(SubagentChange {
        extra: fields,
        ..change
    })
}

fn read_usage(session_id: String, mut fields: Fields) -> Change {
    let mut cost = take_object(&mut fields, "cost");
    let amount = cost.get("amount").and_then(Value::as_f64);
    if amount.is_some() {
        cost.remove("amount");
    }
    if !cost.is_empty() {
        fields.insert("cost".to_string(), Value::Object(cost));
    }
    Change::Usage(UsageChange {
        session_id,
        context_used: take_integer(&mut fields, "used"),
        context_size: take_integer(&mut fields, "size"),
        tokens: None,
        cost: amount,
        extra: fields,
    })
}

fn read_approval(id: Value, mut params: Fields) -> NewRequest {
    let session_id = take_text(&mut params, "sessionId").unwrap_or_default();
    let mut tool_call = None;
    let names_a_call = params
        .get("toolCall")
        .is_some_and(|call| call["toolCallId"].is_string());
    if names_a_call {
        let mut fields = take_object(&mut params, "toolCall");
        fields.remove("sessionUpdate");
        tool_call = Some(read_tool_call(session_id.clone(), false, fields));
    }
    NewRequest {
        kind: RequestKind::Approval,
        session_id,
        request_id: id,
        agent_tool_id: tool_call.as_ref().map(|call| call.agent_tool_id.clone()),
        tool_call,
        server_call: None,
        message: None,
        options: take_present(&mut params, "options").unwrap_or_else(|| json!([])),
        extra: params,
    }
}

fn read_question(id: Value, mut params: Fields) -> NewRequest {
    NewRequest {
        kind: RequestKind::Question,
        session_id: take_text(&mut params, "sessionId").unwrap_or_default(),
        request_id: id,
        agent_tool_id: take_text(&mut params, "toolCallId"),
        tool_call: None,
        server_call: None,
        message: take_text(&mut params, "message"),
        options: take_present(&mut params, "requestedSchema").unwrap_or_else(|| json!({})),
        extra: params,
    }
}

fn has_text(fields: &Fields, name: &str) -> bool {
    fields.get(name).is_some_and(Value::is_string)
}

/// Takes a text field out. A field of another type stays.
fn take_text(fields: &mut Fields, name: &str) -> Option<String> {
    let text = fields.get(name)?.as_str()?.to_string();
    fields.remove(name);
    Some(text)
}

fn take_integer(fields: &mut Fields, name: &str) -> Option<i64> {
    let number = fields.get(name)?.as_i64()?;
    fields.remove(name);
    Some(number)
}

fn take_list(fields: &mut Fields, name: &str) -> Option<Vec<Value>> {
    let list = fields.get(name)?.as_array()?.clone();
    fields.remove(name);
    Some(list)
}

/// Takes an object out. Gives an empty one when the field is missing or of another type.
fn take_object(fields: &mut Fields, name: &str) -> Fields {
    match fields.get(name) {
        Some(Value::Object(object)) => {
            let object = object.clone();
            fields.remove(name);
            object
        }
        _ => Map::new(),
    }
}

/// Takes a field of any type out. `null` counts as missing.
fn take_present(fields: &mut Fields, name: &str) -> Option<Value> {
    fields.remove(name).filter(|value| !value.is_null())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::line::LinePlace;

    fn read(message: Value, sent: &SentRequests) -> Translated {
        let place = LinePlace {
            segment_id: "segment".to_string(),
            number: 1,
        };
        translate_standard(&RawLine::new(place, &message.to_string()), sent)
    }

    fn read_one(message: Value) -> Translated {
        read(message, &SentRequests::default())
    }

    fn update(update: Value) -> Vec<Change> {
        let message = json!({
            "jsonrpc": "2.0",
            "method": "session/update",
            "params": { "sessionId": "made-up", "update": update },
        });
        match read_one(message) {
            Translated::Update(changes) => changes,
            other => panic!("not an update: {other:?}"),
        }
    }

    fn tool_call(fields: Value) -> ToolCallChange {
        match update(fields).as_slice() {
            [Change::ToolCall(change)] => change.clone(),
            other => panic!("not one tool call: {other:?}"),
        }
    }

    fn fields(value: Value) -> Fields {
        value.as_object().unwrap().clone()
    }

    /// The reply to a request with this method.
    fn reply(method: &str, body: Value) -> Translated {
        let mut sent = SentRequests::default();
        sent.note_sent(&json!({ "id": "r-1", "method": method }).to_string());
        let mut message = fields(body);
        message.insert("id".to_string(), json!("r-1"));
        read(Value::Object(message), &sent)
    }

    #[test]
    fn reads_the_pieces_of_messages_and_thoughts() {
        for (kind, role) in [
            ("user_message_chunk", Role::User),
            ("agent_message_chunk", Role::Agent),
            ("agent_thought_chunk", Role::Thought),
        ] {
            let changes = update(json!({
                "sessionUpdate": kind,
                "messageId": "m-1",
                "content": { "type": "text", "text": "Three items" },
            }));
            let expected = MessagePiece {
                session_id: "made-up".to_string(),
                role,
                agent_message_id: Some("m-1".to_string()),
                text: "Three items".to_string(),
                image: None,
                other_content: None,
                extra: Map::new(),
            };
            assert_eq!(changes, [Change::Message(expected)]);
        }
    }

    #[test]
    fn keeps_message_content_that_is_not_text() {
        let piece = |content: Value| match update(
            json!({ "sessionUpdate": "agent_message_chunk", "content": content }),
        )
        .as_slice()
        {
            [Change::Message(piece)] => piece.clone(),
            other => panic!("not one message: {other:?}"),
        };
        let image = piece(json!({ "type": "image", "data": "AAEC", "mimeType": "image/png" }));
        assert_eq!(image.image.unwrap().base64, "AAEC");
        let link = json!({ "type": "resource_link", "uri": "file:///work/list.txt" });
        assert_eq!(piece(link.clone()).other_content, Some(link));
        assert_eq!(piece(json!(4)).other_content, Some(json!(4)));
    }

    #[test]
    fn reads_a_tool_call_that_arrives_in_pieces() {
        let start = tool_call(json!({
            "sessionUpdate": "tool_call",
            "toolCallId": "t-1",
            "name": "Write",
            "title": "Preparing file",
            "kind": "edit",
            "status": "pending",
            "rawInput": {},
            "content": [],
            "locations": [],
            "_meta": { "maker": { "toolName": "Write" } },
        }));
        assert!(start.starts_call);
        assert_eq!(start.is_running(), Some(true));
        assert_eq!(start.title.as_deref(), Some("Preparing file"));
        assert_eq!((start.input, start.output, start.diffs), (None, None, None));
        let extra = json!({ "name": "Write", "_meta": { "maker": { "toolName": "Write" } } });
        assert_eq!(start.extra, fields(extra));

        let middle = tool_call(json!({
            "sessionUpdate": "tool_call_update",
            "toolCallId": "t-1",
            "rawInput": { "path": "/work/list.txt" },
            "locations": [{ "path": "/work/list.txt" }],
            "content": [{ "type": "diff", "path": "/work/list.txt", "oldText": null, "newText": "one\n" }],
        }));
        assert!(!middle.starts_call);
        assert_eq!(middle.is_running(), None);
        assert_eq!(middle.title, None);
        assert_eq!(
            middle.input.as_deref(),
            Some("{\"path\":\"/work/list.txt\"}")
        );
        assert_eq!(middle.locations, Some(vec!["/work/list.txt".to_string()]));
        let diff = WholeDiff {
            path: "/work/list.txt".to_string(),
            first_line: None,
            old_text: None,
            new_text: Some("one\n".to_string()),
        };
        assert_eq!(middle.diffs, Some(vec![diff]));
        assert!(middle.extra.is_empty());

        let end = tool_call(json!({
            "sessionUpdate": "tool_call_update",
            "toolCallId": "t-1",
            "status": "completed",
            "rawOutput": "File written",
        }));
        assert_eq!(end.is_running(), Some(false));
        assert_eq!(end.output.as_deref(), Some("File written"));
        assert_eq!(end.diffs, None);
    }

    #[test]
    fn sorts_the_content_of_a_tool_call() {
        let change = tool_call(json!({
            "sessionUpdate": "tool_call_update",
            "toolCallId": "t-1",
            "status": "completed",
            "rawOutput": { "exit_code": 0 },
            "locations": [{ "path": "/work/list.txt", "line": 4 }],
            "content": [
                { "type": "content", "content": { "type": "text", "text": "first" } },
                { "type": "content", "content": { "type": "image", "data": "AAEC" } },
                { "type": "content", "content": { "type": "text", "text": "second" } },
                { "type": "terminal", "terminalId": "x-1" },
            ],
        }));
        assert_eq!(change.output.as_deref(), Some("first\nsecond"));
        assert_eq!(change.images.len(), 1);
        assert_eq!(change.locations, Some(vec!["/work/list.txt".to_string()]));
        assert_eq!(
            change.extra,
            fields(json!({
                "rawOutput": { "exit_code": 0 },
                "locations": [{ "path": "/work/list.txt", "line": 4 }],
                "content": [{ "type": "terminal", "terminalId": "x-1" }],
            }))
        );
    }

    #[test]
    fn the_parts_of_a_change_know_their_places() {
        let first_lines = |locations: Value| {
            let part = json!({ "type": "diff", "path": "/work/a", "oldText": "a", "newText": "b" });
            let change = tool_call(json!({
                "sessionUpdate": "tool_call_update",
                "toolCallId": "t-1",
                "content": [part, part],
                "locations": locations,
            }));
            let diffs = change.diffs.unwrap();
            [diffs[0].first_line, diffs[1].first_line]
        };
        let place = |path: &str, line: i64| json!({ "path": path, "line": line });
        assert_eq!(
            first_lines(json!([place("/work/a", 4), place("/work/a", 90)])),
            [Some(4), Some(90)]
        );
        assert_eq!(
            first_lines(json!([place("/work/b", 4), place("/work/a", 0)])),
            [None, None]
        );
        // One place for the file says nothing of its parts.
        assert_eq!(first_lines(json!([place("/work/a", 4)])), [None, None]);
    }

    #[test]
    fn reads_what_belongs_to_the_session() {
        let entries = json!([{ "content": "Sort", "status": "pending", "priority": "low" }]);
        assert_eq!(
            update(json!({ "sessionUpdate": "plan", "entries": entries })),
            [Change::Plan(entries)]
        );
        let commands = json!([{ "name": "review", "description": "Reviews a change" }]);
        assert_eq!(
            update(
                json!({ "sessionUpdate": "available_commands_update", "availableCommands": commands })
            ),
            [Change::Commands(slash_commands(&commands))]
        );
        let options = json!([{ "id": "model", "currentValue": "small" }]);
        assert_eq!(
            update(json!({ "sessionUpdate": "config_option_update", "configOptions": options })),
            read_options(&options)
        );
        assert_eq!(
            update(json!({ "sessionUpdate": "current_mode_update", "currentModeId": "plan" })),
            [Change::Chosen(ChosenOptions {
                mode: Some("plan".to_string()),
                ..ChosenOptions::default()
            })]
        );
        assert_eq!(
            update(
                json!({ "sessionUpdate": "session_info_update", "title": "Lists", "updatedAt": "today" })
            ),
            [
                Change::Title(Some("Lists".to_string())),
                Change::SegmentExtra(fields(json!({ "updatedAt": "today" })))
            ]
        );
        assert_eq!(
            update(json!({ "sessionUpdate": "session_info_update", "title": null })),
            [Change::Title(None)]
        );
        // No title is not the same as an empty one.
        let meta = json!({ "_meta": { "maker": { "state": "idle" } } });
        let mut without_title = fields(meta.clone());
        without_title.insert("sessionUpdate".to_string(), json!("session_info_update"));
        assert_eq!(
            update(Value::Object(without_title)),
            [Change::SegmentExtra(fields(meta))]
        );
    }

    #[test]
    fn reads_usage() {
        let changes = update(json!({
            "sessionUpdate": "usage_update",
            "used": 1200,
            "size": 200_000,
            "cost": { "amount": 0.25, "currency": "USD" },
        }));
        let expected = UsageChange {
            session_id: "made-up".to_string(),
            context_used: Some(1200),
            context_size: Some(200_000),
            tokens: None,
            cost: Some(0.25),
            extra: fields(json!({ "cost": { "currency": "USD" } })),
        };
        assert_eq!(changes, [Change::Usage(expected)]);
    }

    #[test]
    fn reads_a_subagent() {
        let changes = update(json!({
            "sessionUpdate": "subagent_update",
            "sessionId": "child",
            "title": "Count the items",
            "description": "Explore",
            "state": { "state": "idle", "stopReason": "end_turn" },
            "capabilities": {},
        }));
        let expected = SubagentChange {
            agent_session_id: "child".to_string(),
            agent_tool_id: None,
            title: Some("Count the items".to_string()),
            kind: Some("Explore".to_string()),
            state: Some("idle".to_string()),
            stop_reason: Some("end_turn".to_string()),
            extra: fields(json!({ "capabilities": {} })),
        };
        assert_eq!(changes, [Change::Subagent(expected)]);
    }

    #[test]
    fn keeps_what_it_does_not_know() {
        let unknown = |kind: &str, rest: Value| {
            [Change::Unknown {
                kind: kind.to_string(),
                fields: fields(rest),
            }]
        };
        assert_eq!(
            update(json!({ "sessionUpdate": "made_up", "anything": { "nested": true } })),
            unknown("made_up", json!({ "anything": { "nested": true } }))
        );
        assert_eq!(
            update(json!({ "a": 1 })),
            unknown("unnamed", json!({ "a": 1 }))
        );
        // A tool call with no ID can't be matched to a row.
        assert_eq!(
            update(json!({ "sessionUpdate": "tool_call", "title": "Read" })),
            unknown("tool_call", json!({ "title": "Read" }))
        );

        let change = tool_call(json!({
            "sessionUpdate": "tool_call",
            "toolCallId": "t-1",
            "title": 5,
            "status": "made_up_status",
            "kind": "made_up_kind",
            "madeUpField": [1],
        }));
        let beside_the_update = read_one(json!({
            "method": "session/update",
            "params": { "update": { "sessionUpdate": "made_up", "a": 1 }, "a": 2, "_meta": { "b": 3 } },
        }));
        let [kept] = unknown("made_up", json!({ "a": 1, "_meta": { "b": 3 } }));
        assert_eq!(beside_the_update, Translated::Update(vec![kept]));

        assert_eq!(change.status.as_deref(), Some("made_up_status"));
        assert_eq!(change.kind.as_deref(), Some("made_up_kind"));
        assert_eq!(change.title, None);
        assert_eq!(
            change.extra,
            fields(json!({ "title": 5, "madeUpField": [1] }))
        );
    }

    #[test]
    fn a_line_with_nothing_for_the_record_says_nothing() {
        for message in [
            json!(null),
            json!([1, 2]),
            json!({ "method": "quota/status_update", "params": {} }),
            json!({ "id": 9, "result": {} }),
            json!({ "id": 9, "method": "made_up/request" }),
        ] {
            assert_eq!(read_one(message), Translated::Nothing);
        }
        let place = LinePlace {
            segment_id: "segment".to_string(),
            number: 1,
        };
        let line = RawLine::new(place, "a warning, not JSON");
        assert_eq!(
            translate_standard(&line, &SentRequests::default()),
            Translated::Nothing
        );
    }

    #[test]
    fn reads_an_approval_with_its_tool_call() {
        let options = json!([{ "optionId": "yes", "name": "Yes", "kind": "allow_once" }]);
        let translated = read_one(json!({
            "id": 0,
            "method": "session/request_permission",
            "params": {
                "sessionId": "made-up",
                "toolCall": { "sessionUpdate": "tool_call", "toolCallId": "t-1", "title": "Write list.txt", "status": "pending" },
                "options": options,
                "madeUpField": 1,
            },
        }));
        let Translated::Request(request) = translated else {
            panic!("not a request: {translated:?}");
        };
        assert_eq!(request.kind, RequestKind::Approval);
        assert_eq!(request.request_id, json!(0));
        assert_eq!(request.agent_tool_id.as_deref(), Some("t-1"));
        let tool_call = request.tool_call.unwrap();
        assert_eq!(tool_call.title.as_deref(), Some("Write list.txt"));
        assert!(tool_call.extra.is_empty());
        assert_eq!(request.options, options);
        assert_eq!(request.extra, fields(json!({ "madeUpField": 1 })));
    }

    #[test]
    fn reads_a_question() {
        let form = json!({ "type": "object", "properties": { "colour": { "type": "string" } } });
        let translated = read_one(json!({
            "id": "q-1",
            "method": "elicitation/create",
            "params": {
                "sessionId": "made-up",
                "toolCallId": "t-1",
                "mode": "form",
                "message": "Which colour?",
                "requestedSchema": form,
            },
        }));
        let expected = NewRequest {
            kind: RequestKind::Question,
            session_id: "made-up".to_string(),
            request_id: json!("q-1"),
            agent_tool_id: Some("t-1".to_string()),
            tool_call: None,
            server_call: None,
            message: Some("Which colour?".to_string()),
            options: form,
            extra: fields(json!({ "mode": "form" })),
        };
        assert_eq!(translated, Translated::Request(Box::new(expected)));
    }

    #[test]
    fn reads_the_command_that_a_tool_runs() {
        let command = |input: Value| {
            let update =
                json!({ "sessionUpdate": "tool_call", "toolCallId": "t-1", "rawInput": input });
            tool_call(update).command
        };
        let text = "sort 'my list.txt' | head";
        assert_eq!(command(json!({ "command": text })).as_deref(), Some(text));
        let parts = json!({ "command": ["sh", "-c", "echo it's; rm \"a b\"", ""] });
        assert_eq!(
            command(parts).as_deref(),
            Some("sh -c 'echo it'\\''s; rm \"a b\"' ''")
        );
        assert_eq!(command(json!({ "command": ["sort", 4] })), None);
        assert_eq!(command(json!({ "path": "/work" })), None);
        assert_eq!(command(json!("sort")), None);
    }

    #[test]
    fn reads_the_reply_to_a_prompt() {
        let ended = reply(
            "session/prompt",
            json!({ "result": { "stopReason": "end_turn", "usage": { "totalTokens": 40 }, "_meta": { "a": 1 } } }),
        );
        assert_eq!(
            ended,
            Translated::PromptEnded {
                changes: Vec::new(),
                end: PromptEnd {
                    stop_reason: Some("end_turn".to_string()),
                    error: None,
                    tokens: Some(json!({ "totalTokens": 40 })),
                    extra: fields(json!({ "_meta": { "a": 1 } })),
                },
            }
        );

        for (error, text) in [
            (json!({ "code": -1, "message": "No credit" }), "No credit"),
            (
                json!({ "code": -1, "message": "Internal error", "data": { "message": "No such model." } }),
                "Internal error: No such model.",
            ),
        ] {
            let failed = reply("session/prompt", json!({ "error": error }));
            let Translated::PromptEnded { end, .. } = failed else {
                panic!("not an end: {failed:?}");
            };
            assert_eq!(end.stop_reason, None);
            assert_eq!(end.error.as_deref(), Some(text));
            assert_eq!(end.extra["error"], error);
        }
    }

    #[test]
    fn reads_the_options_of_a_session_from_its_replies() {
        let options = json!([{ "id": "model" }]);
        for method in ["session/new", "session/resume", "session/set_config_option"] {
            assert_eq!(
                reply(method, json!({ "result": { "configOptions": options } })),
                Translated::Update(read_options(&options))
            );
        }
        assert_eq!(
            reply("session/set_mode", json!({ "result": {} })),
            Translated::Nothing
        );
    }
}
