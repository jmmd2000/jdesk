//! Compares what the reads of a screen cost in a small record and in a large one.
//!
//! The cost is the number of SQLite's own steps and not a time, so a slow PC changes nothing. A read that looks through a
//! whole table, for want of an index, costs hundreds of times as much in the large record.

use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use jdesk_core::record::Patch;
use serde_json::json;

use crate::testing::{chat, folder, message, segment, tool_call, turn};
use crate::write::LARGEST_WRITE;
use crate::{Database, Reader, StoreError};

const PAGE: u32 = 20;
/// How many of SQLite's steps pass between two counts.
const COUNT_EVERY: i32 = 10;
/// How many times as much a read may cost in the large record. The trees of its indexes are deeper.
const MOST_GROWTH: u64 = 4;

/// The rows of a chat. Each turn has a message and a tool call.
fn rows_of_chat(number: i64, turns: i64) -> Vec<Patch> {
    let id = format!("chat-{number}");
    let segment_id = format!("{id}-segment");
    let mut rows = vec![chat(&id, number), segment(&segment_id, &id, 1)];
    for position in 1..=turns {
        let turn_id = format!("{id}-turn-{position}");
        let mut ended = turn(&turn_id, &segment_id, position);
        ended.fields.insert("status".to_string(), json!("ended"));
        rows.push(ended);
        let message_id = format!("{segment_id}-{position}-message");
        rows.push(message(&message_id, &id, &turn_id, position * 2));
        let call_id = format!("{segment_id}-{position}-call");
        rows.push(tool_call(&call_id, &id, &turn_id, position * 2 + 1));
    }
    rows
}

/// What each read costs in a record with this many chats. The newest chat is a long one.
fn costs(chats: i64, turns_of_newest: i64) -> Vec<(&'static str, u64)> {
    let parent = tempfile::tempdir().unwrap();
    let folder = folder(&parent);
    let mut database = Database::open(&folder).unwrap();
    // Nothing here has to outlive the test.
    database
        .connection
        .pragma_update(None, "synchronous", "OFF")
        .unwrap();
    let mut rows: Vec<Patch> = (1..chats)
        .flat_map(|number| rows_of_chat(number, 20))
        .collect();
    rows.extend(rows_of_chat(chats, turns_of_newest));
    let long = format!("chat-{chats}");
    for some in rows.chunks(LARGEST_WRITE) {
        database.write(some).unwrap();
    }

    let mut reader = Reader::open(&folder).unwrap();
    let steps = Arc::new(AtomicU64::new(0));
    let counted = Arc::clone(&steps);
    let count = move || {
        counted.fetch_add(1, Ordering::Relaxed);
        false
    };
    reader
        .connection
        .progress_handler(COUNT_EVERY, Some(count))
        .unwrap();
    let newest = reader.change().unwrap() - 1;
    let mut cost = |name, read: &dyn Fn(&mut Reader) -> Result<(), StoreError>| {
        steps.store(0, Ordering::Relaxed);
        read(&mut reader).unwrap();
        (name, steps.load(Ordering::Relaxed))
    };
    vec![
        cost("the chat list", &|reader| {
            reader.chats(None, PAGE, None).map(drop)
        }),
        cost("a long chat", &|reader| {
            reader.history(&long, None, PAGE).map(drop)
        }),
        cost("the middle of a long chat", &|reader| {
            reader.history(&long, Some(30), PAGE).map(drop)
        }),
        cost("the start of a chat's agent", &|reader| {
            reader.resume_point(&long).map(drop)
        }),
        cost("the changes since the last look", &|reader| {
            reader.changes(newest, PAGE).map(drop)
        }),
    ]
}

#[test]
fn a_screen_costs_no_more_to_read_in_a_large_record() {
    let small = costs(25, 20);
    let large = costs(400, 4_000);
    for ((name, small), (_, large)) in small.into_iter().zip(large) {
        assert!(
            large <= (small + 10) * MOST_GROWTH,
            "{name} costs {large}, and {small} in a small record"
        );
    }
}
