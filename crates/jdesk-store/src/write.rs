//! Writes to the record tables.

use std::collections::HashMap;

use jdesk_core::api::Gone;
use jdesk_core::record::{Patch, Row, Table};
use rusqlite::types::Value as SQLValue;
use rusqlite::{Connection, OptionalExtension, params_from_iter};
use serde_json::{Map, Value};

use crate::content::named_hashes;
use crate::tables::{columns, read_rows, to_sql};
use crate::{Database, StoreError};

/// The most rows one write may touch, so that a bulk write never holds up a live chat.
pub const LARGEST_WRITE: usize = 200;

/// What a write did.
#[derive(Debug, Clone, PartialEq)]
pub struct Written {
    pub change: i64,
    /// Each row the write touched, as it is now.
    pub rows: Vec<Row>,
    /// The chats whose generation the write changed.
    pub gone: Vec<Gone>,
}

impl Database {
    /// Applies the patches in order as one write, all or none. It raises the change number by one and stamps each row.
    /// A row can only point at a row that exists or that an earlier patch creates.
    pub fn write(&mut self, patches: &[Patch]) -> Result<Written, StoreError> {
        self.write_and_take(patches, &[])
    }

    /// Writes, and deletes the queued prompts that the write turns into messages.
    pub(crate) fn write_and_take(
        &mut self,
        patches: &[Patch],
        taken_prompts: &[String],
    ) -> Result<Written, StoreError> {
        if patches.is_empty() || patches.len() > LARGEST_WRITE {
            return Err(StoreError::WriteSize(patches.len()));
        }

        let transaction = self.connection.transaction()?;
        let change = change_number(&transaction)? + 1;
        let mut old_generations = HashMap::new();
        for patch in patches {
            if patch.table == Table::Chat {
                let old = generation(&transaction, &patch.id)?;
                old_generations.entry(patch.id.as_str()).or_insert(old);
            }
            apply(&transaction, patch, change)?;
        }
        for prompt_id in taken_prompts {
            transaction.execute("DELETE FROM queued_prompt WHERE id = ?1", [prompt_id])?;
        }
        transaction.execute(
            "INSERT INTO meta (key, value) VALUES ('change', ?1) ON CONFLICT (key) DO UPDATE SET value = excluded.value",
            [change.to_string()],
        )?;

        // Reading a row back also checks it: a value that the row's type does not allow undoes the write.
        let mut rows = Vec::new();
        let mut gone = Vec::new();
        for (index, patch) in patches.iter().enumerate() {
            let patched_again = patches[index + 1..]
                .iter()
                .any(|later| later.table == patch.table && later.id == patch.id);
            if !patched_again {
                rows.extend(read_rows(
                    &transaction,
                    patch.table,
                    "WHERE id = ?1",
                    [&patch.id],
                )?);
            }
        }
        for row in &rows {
            check_content(&transaction, row)?;
            if let Row::Chat(chat) = row
                && let Some(Some(old)) = old_generations.get(chat.id.as_str())
                && *old != chat.generation
            {
                gone.push(Gone {
                    chat_id: chat.id.clone(),
                    generation: chat.generation,
                    change,
                });
            }
        }
        transaction.commit()?;
        Ok(Written { change, rows, gone })
    }
}

/// Fails when the row names a content file that the store does not have.
fn check_content(connection: &Connection, row: &Row) -> Result<(), StoreError> {
    for hash in named_hashes(row) {
        let is_known = connection
            .prepare_cached("SELECT 1 FROM content WHERE hash = ?1")?
            .exists([hash])?;
        if !is_known {
            return Err(StoreError::ContentMissing(hash.to_string()));
        }
    }
    Ok(())
}

/// The chat's generation. `None` when there is no such chat yet.
fn generation(connection: &Connection, chat_id: &str) -> Result<Option<i64>, StoreError> {
    let generation = connection
        .prepare_cached("SELECT generation FROM chat WHERE id = ?1")?
        .query_row([chat_id], |row| row.get(0))
        .optional()?;
    Ok(generation)
}

/// The number of the last write. Zero before the first one.
pub(crate) fn change_number(connection: &Connection) -> Result<i64, StoreError> {
    let number = connection.query_row(
        "SELECT COALESCE((SELECT CAST(value AS INTEGER) FROM meta WHERE key = 'change'), 0)",
        [],
        |row| row.get(0),
    )?;
    Ok(number)
}

fn apply(connection: &Connection, patch: &Patch, change: i64) -> Result<(), StoreError> {
    let table = patch.table.name();
    let mut names = vec!["id", "change"];
    let mut values = vec![SQLValue::Text(patch.id.clone()), SQLValue::Integer(change)];
    for (field, value) in &patch.fields {
        let refused = || StoreError::BadField {
            table,
            field: field.clone(),
        };
        let (column, kind) = columns(patch.table)
            .iter()
            .find(|(column, _)| column == field)
            .ok_or_else(refused)?;
        names.push(column);
        if *column == "extra" {
            let new = value.as_object().ok_or_else(refused)?;
            let mut extra = stored_extra(connection, patch)?;
            merge(&mut extra, new);
            values.push(SQLValue::Text(Value::Object(extra).to_string()));
        } else {
            values.push(to_sql(*kind, value).ok_or_else(refused)?);
        }
    }

    let settings: Vec<String> = names
        .iter()
        .enumerate()
        .skip(1)
        .map(|(index, column)| format!("{column} = ?{}", index + 1))
        .collect();
    let update = format!("UPDATE {table} SET {} WHERE id = ?1", settings.join(", "));
    let updated = connection
        .prepare_cached(&update)?
        .execute(params_from_iter(&values))?;
    if updated > 0 {
        return Ok(());
    }

    let places: Vec<String> = (1..=names.len())
        .map(|number| format!("?{number}"))
        .collect();
    let insert = format!(
        "INSERT INTO {table} ({}) VALUES ({})",
        names.join(", "),
        places.join(", ")
    );
    connection
        .prepare_cached(&insert)?
        .execute(params_from_iter(&values))?;
    Ok(())
}

/// The row's `extra` as it is now. Empty when there is no such row yet.
fn stored_extra(connection: &Connection, patch: &Patch) -> Result<Map<String, Value>, StoreError> {
    let sql = format!("SELECT extra FROM {} WHERE id = ?1", patch.table.name());
    let stored: Option<String> = connection
        .prepare_cached(&sql)?
        .query_row([&patch.id], |row| row.get(0))
        .optional()?;
    match stored {
        Some(text) => serde_json::from_str(&text).map_err(StoreError::BadRow),
        None => Ok(Map::new()),
    }
}

/// Adds the fields of `new` to `into`. An object inside an object is merged too. Anything else is replaced.
fn merge(into: &mut Map<String, Value>, new: &Map<String, Value>) {
    for (name, value) in new {
        match (into.get_mut(name), value) {
            (Some(Value::Object(old)), Value::Object(new)) => merge(old, new),
            _ => {
                into.insert(name.clone(), value.clone());
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;
    use crate::testing::{chat, folder, message, patch, segment, turn};
    use crate::{DataFolder, Reader};

    fn open(folder: &DataFolder) -> (Database, Reader) {
        (
            Database::open(folder).unwrap(),
            Reader::open(folder).unwrap(),
        )
    }

    #[test]
    fn each_write_raises_the_change_number_by_one_and_stamps_its_rows() {
        let parent = tempfile::tempdir().unwrap();
        let (mut database, reader) = open(&folder(&parent));

        let first = database.write(&[chat("one", 1), chat("two", 2)]).unwrap();
        assert_eq!(first.change, 1);
        assert!(first.rows.iter().all(|row| row.change() == 1));

        let second = database
            .write(&[patch(Table::Chat, "two", json!({ "title": "Lists" }))])
            .unwrap();
        assert_eq!(second.change, 2);
        assert_eq!(second.rows.len(), 1);
        assert_eq!(reader.change().unwrap(), 2);
    }

    #[test]
    fn a_patch_sets_only_the_fields_it_names() {
        let parent = tempfile::tempdir().unwrap();
        let (mut database, _) = open(&folder(&parent));
        database.write(&[chat("one", 1)]).unwrap();

        let written = database
            .write(&[
                patch(
                    Table::Chat,
                    "one",
                    json!({ "title": "Lists", "extra": { "a": [1] } }),
                ),
                patch(Table::Chat, "one", json!({ "trace_whole": false })),
            ])
            .unwrap();

        assert_eq!(written.rows.len(), 1);
        let Row::Chat(chat) = &written.rows[0] else {
            panic!("not a chat: {:?}", written.rows);
        };
        assert_eq!(chat.folder, "/work/lists");
        assert_eq!(chat.title.as_deref(), Some("Lists"));
        assert_eq!(chat.extra["a"], json!([1]));
        assert!(!chat.trace_whole);
    }

    #[test]
    fn extra_fields_that_arrive_in_pieces_add_up() {
        let parent = tempfile::tempdir().unwrap();
        let (mut database, _) = open(&folder(&parent));
        let extra = |fields: Value| patch(Table::Chat, "one", json!({ "extra": fields }));

        database
            .write(&[chat("one", 1), extra(json!({ "a": { "b": 1, "c": [1] } }))])
            .unwrap();
        let written = database
            .write(&[extra(json!({ "a": { "c": [2], "d": 3 }, "e": null }))])
            .unwrap();

        let Row::Chat(chat) = &written.rows[0] else {
            panic!("not a chat: {:?}", written.rows);
        };
        let expected = json!({ "a": { "b": 1, "c": [2], "d": 3 }, "e": null });
        assert_eq!(json!(chat.extra), expected);
    }

    #[test]
    fn a_refused_patch_undoes_the_whole_write() {
        let parent = tempfile::tempdir().unwrap();
        let (mut database, mut reader) = open(&folder(&parent));

        let refused = [
            ("a field no table has", json!({ "colour": "red" })),
            ("the change number", json!({ "change": 9 })),
            ("text for a number", json!({ "created_at": "today" })),
            (
                "a value the type does not list",
                json!({ "origin": "elsewhere" }),
            ),
            ("a list for an object", json!({ "extra": [] })),
            (
                "a parent that does not exist",
                json!({ "parent_chat_id": "none" }),
            ),
        ];
        for (reason, fields) in refused {
            let result = database.write(&[chat("one", 1), patch(Table::Chat, "one", fields)]);
            assert!(result.is_err(), "took {reason}");
        }

        assert_eq!(reader.change().unwrap(), 0);
        assert!(reader.chats(None, 10).unwrap().chats.is_empty());
    }

    #[test]
    fn a_write_has_a_size_limit() {
        let parent = tempfile::tempdir().unwrap();
        let (mut database, _) = open(&folder(&parent));
        let chats: Vec<Patch> = (0..=LARGEST_WRITE as i64)
            .map(|number| chat(&number.to_string(), number))
            .collect();

        assert!(matches!(database.write(&[]), Err(StoreError::WriteSize(0))));
        assert!(matches!(
            database.write(&chats),
            Err(StoreError::WriteSize(201))
        ));
        assert!(database.write(&chats[1..]).is_ok());
    }

    #[test]
    fn only_a_changed_generation_makes_a_chat_gone() {
        let parent = tempfile::tempdir().unwrap();
        let (mut database, _) = open(&folder(&parent));
        let generation = |number: i64| patch(Table::Chat, "one", json!({ "generation": number }));

        let created = database.write(&[chat("one", 1), generation(1)]).unwrap();
        assert_eq!(created.gone, []);
        assert_eq!(database.write(&[generation(1)]).unwrap().gone, []);
        assert_eq!(
            database.write(&[generation(2)]).unwrap().gone,
            [Gone {
                chat_id: "one".to_string(),
                generation: 2,
                change: 3
            }]
        );
    }

    #[test]
    fn a_thread_row_needs_its_turn() {
        let parent = tempfile::tempdir().unwrap();
        let (mut database, _) = open(&folder(&parent));
        let rows = [
            chat("one", 1),
            segment("one-s", "one", 1),
            turn("one-t", "one-s", 1),
            message("one-m", "one", "one-t", 1),
        ];

        assert!(database.write(&[rows[0].clone(), rows[3].clone()]).is_err());
        assert_eq!(database.write(&rows).unwrap().rows.len(), 4);
    }
}
