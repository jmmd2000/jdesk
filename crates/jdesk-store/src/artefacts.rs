//! The artefacts of the chats, with a version for each content a file has had.

use std::collections::HashMap;

use jdesk_core::api::{ArtefactsListReply, ChatRowsReply};
use jdesk_core::artefact::{Artefact, ArtefactKind, ArtefactVersion};
use jdesk_core::record::{Patch, Row, Table};
use rusqlite::{Connection, OptionalExtension};
use serde_json::{Value, json};

use crate::content::hash_of;
use crate::read::ListPlace;
use crate::tables::read_rows;
use crate::write::change_number;
use crate::{ContentStore, Database, Reader, StoreError, Written};

/// A file as it was found in a chat's artefacts folder.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FoundFile {
    pub chat_id: String,
    /// The path from the chat's artefacts folder.
    pub path: String,
    pub kind: ArtefactKind,
    pub bytes: Vec<u8>,
    /// When the file last changed, in UTC milliseconds.
    pub changed_at: i64,
}

/// The IDs for the rows that a found file may need.
pub struct NewIDs {
    pub artefact: String,
    pub version: String,
}

/// Joins the first version of an artefact. Its change number says when the artefact was found, and never changes.
const FIRST_VERSION: &str =
    "JOIN artefact_version AS first ON first.artefact_id = artefact.id AND first.position = 1";

impl Database {
    /// Keeps the file's content as a new version, unless it is that of the newest one. `at` is the time now.
    pub fn keep_version(
        &mut self,
        contents: &ContentStore,
        file: &FoundFile,
        ids: NewIDs,
        at: i64,
    ) -> Result<Option<Written>, StoreError> {
        let newest: Option<(String, i64, String)> = self
            .connection
            .query_row(
                "SELECT artefact.id, version.position, version.content_hash FROM artefact
                 JOIN artefact_version AS version ON version.artefact_id = artefact.id
                 WHERE artefact.chat_id = ?1 AND artefact.path = ?2
                 ORDER BY version.position DESC LIMIT 1",
                [&file.chat_id, &file.path],
                |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
            )
            .optional()?;
        let mut patches = Vec::new();
        let (artefact_id, position) = match newest {
            Some((_, _, hash)) if hash == hash_of(&file.bytes) => return Ok(None),
            Some((id, position, _)) => {
                patches.push(patch(Table::Artefact, &id, json!({ "kind": file.kind })));
                (id, position + 1)
            }
            None => {
                let fields = json!({
                    "chat_id": file.chat_id,
                    "path": file.path,
                    "kind": file.kind,
                    "created_at": file.changed_at,
                });
                patches.push(patch(Table::Artefact, &ids.artefact, fields));
                (ids.artefact, 1)
            }
        };
        let version = json!({
            "artefact_id": artefact_id,
            "turn_id": turn_at(&self.connection, &file.chat_id, file.changed_at)?,
            "position": position,
            "content_hash": contents.save(self, &file.bytes, at)?,
            "size": file.bytes.len(),
            "seen_at": file.changed_at,
        });
        patches.push(patch(Table::ArtefactVersion, &ids.version, version));
        self.write(&patches).map(Some)
    }
}

/// The turn of the chat that ran at this time. A turn that runs now is the next best, because the clock can jump.
fn turn_at(connection: &Connection, chat_id: &str, at: i64) -> Result<Option<String>, StoreError> {
    let turn = connection
        .query_row(
            "SELECT turn.id, turn.started_at <= ?2 AND COALESCE(turn.ended_at >= ?2, TRUE) AS ran_then
             FROM turn JOIN segment ON segment.id = turn.segment_id
             WHERE segment.chat_id = ?1 AND (ran_then OR turn.status = 'running')
             ORDER BY ran_then DESC, segment.position DESC, turn.position DESC LIMIT 1",
            (chat_id, at),
            |row| row.get(0),
        )
        .optional()?;
    Ok(turn)
}

fn patch(table: Table, id: &str, fields: Value) -> Patch {
    let fields = match fields {
        Value::Object(fields) => fields,
        _ => serde_json::Map::new(),
    };
    Patch {
        table,
        id: id.to_string(),
        fields,
    }
}

impl Reader {
    /// Every artefact of a chat with all its versions. `None` when there is no such chat.
    pub fn chat_artefacts(&mut self, chat_id: &str) -> Result<Option<ChatRowsReply>, StoreError> {
        let snapshot = self.connection.transaction()?;
        if read_rows(&snapshot, Table::Chat, "WHERE id = ?1", [chat_id])?.is_empty() {
            return Ok(None);
        }
        let mut rows = read_rows(
            &snapshot,
            Table::Artefact,
            &format!(
                "{FIRST_VERSION} WHERE artefact.chat_id = ?1 ORDER BY first.change, artefact.id"
            ),
            [chat_id],
        )?;
        rows.extend(versions_of(&snapshot, &rows)?);
        Ok(Some(ChatRowsReply {
            change: change_number(&snapshot)?,
            rows,
        }))
    }

    /// A page of the artefacts of every chat, the one found last first, each with all its versions in order.
    pub fn artefacts(
        &mut self,
        after: Option<&ListPlace>,
        limit: u32,
    ) -> Result<ArtefactsListReply, StoreError> {
        let snapshot = self.connection.transaction()?;
        let newest = ListPlace::newest();
        let after = after.unwrap_or(&newest);
        // One more than the page holds, to see whether another page follows.
        let mut rows = read_rows(
            &snapshot,
            Table::Artefact,
            &format!(
                "{FIRST_VERSION} WHERE (first.change, artefact.id) < (?1, ?2)
                 ORDER BY first.change DESC, artefact.id DESC LIMIT ?3"
            ),
            (after.change, &after.id, limit + 1),
        )?;
        let more = rows.len() > limit as usize;
        rows.truncate(limit as usize);
        let last = match rows.last() {
            Some(Row::Artefact(last)) if more => Some(last.id.clone()),
            _ => None,
        };
        rows.extend(versions_of(&snapshot, &rows)?);
        let next = last.and_then(|id| {
            let change = rows.iter().find_map(|row| match row {
                Row::ArtefactVersion(version) if version.artefact_id == id => Some(version.change),
                _ => None,
            })?;
            Some(ListPlace { change, at: 0, id }.to_cursor())
        });
        Ok(ArtefactsListReply {
            change: change_number(&snapshot)?,
            rows,
            next,
        })
    }

    /// When each artefact's newest version changed, by chat and path.
    pub fn newest_versions(&self) -> Result<HashMap<(String, String), i64>, StoreError> {
        let times = self
            .connection
            .prepare(
                "SELECT artefact.chat_id, artefact.path, version.seen_at FROM artefact
                 JOIN artefact_version AS version ON version.artefact_id = artefact.id
                 ORDER BY version.position",
            )?
            .query_map([], |row| Ok(((row.get(0)?, row.get(1)?), row.get(2)?)))?
            .collect::<Result<HashMap<(String, String), i64>, rusqlite::Error>>()?;
        Ok(times)
    }

    pub fn artefact(&self, id: &str) -> Result<Option<Artefact>, StoreError> {
        let row = read_rows(&self.connection, Table::Artefact, "WHERE id = ?1", [id])?.pop();
        Ok(match row {
            Some(Row::Artefact(artefact)) => Some(artefact),
            _ => None,
        })
    }

    pub fn artefact_version(
        &self,
        artefact_id: &str,
        position: i64,
    ) -> Result<Option<ArtefactVersion>, StoreError> {
        let row = read_rows(
            &self.connection,
            Table::ArtefactVersion,
            "WHERE artefact_id = ?1 AND position = ?2",
            (artefact_id, position),
        )?
        .pop();
        Ok(match row {
            Some(Row::ArtefactVersion(version)) => Some(version),
            _ => None,
        })
    }
}

/// Every version of the artefacts in `rows`.
fn versions_of(connection: &Connection, rows: &[Row]) -> Result<Vec<Row>, StoreError> {
    let mut versions = Vec::new();
    for row in rows {
        if let Row::Artefact(artefact) = row {
            versions.extend(read_rows(
                connection,
                Table::ArtefactVersion,
                "WHERE artefact_id = ?1 ORDER BY position",
                [&artefact.id],
            )?);
        }
    }
    Ok(versions)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::DataFolder;
    use crate::testing::{chat, folder, segment, turn};

    struct Store {
        _parent: tempfile::TempDir,
        folder: DataFolder,
        database: Database,
        contents: ContentStore,
        count: u32,
    }

    /// Two chats. The first one has a turn that ran from 100 to 200 and one that runs since 300.
    fn store() -> Store {
        let parent = tempfile::tempdir().unwrap();
        let folder = folder(&parent);
        let mut database = Database::open(&folder).unwrap();
        let time = |mut row: Patch, fields: Value| {
            row.fields.extend(fields.as_object().unwrap().clone());
            row
        };
        database
            .write(&[
                chat("one", 1),
                chat("two", 1),
                segment("s", "one", 1),
                time(
                    turn("old", "s", 1),
                    json!({ "started_at": 100, "ended_at": 200, "status": "ended" }),
                ),
                time(turn("new", "s", 2), json!({ "started_at": 300 })),
            ])
            .unwrap();
        Store {
            _parent: parent,
            contents: ContentStore::new(&folder),
            folder,
            database,
            count: 0,
        }
    }

    impl Store {
        fn keep(&mut self, chat_id: &str, path: &str, text: &str, changed_at: i64) -> bool {
            self.count += 1;
            let file = FoundFile {
                chat_id: chat_id.to_string(),
                path: path.to_string(),
                kind: ArtefactKind::Text,
                bytes: text.as_bytes().to_vec(),
                changed_at,
            };
            let ids = NewIDs {
                artefact: format!("a{}", self.count),
                version: format!("v{}", self.count),
            };
            let kept = self.database.keep_version(&self.contents, &file, ids, 9);
            kept.unwrap().is_some()
        }

        fn versions(&self, chat_id: &str) -> Vec<(i64, Option<String>)> {
            let mut reader = Reader::open(&self.folder).unwrap();
            let rows = reader.chat_artefacts(chat_id).unwrap().unwrap().rows;
            rows.into_iter()
                .filter_map(|row| match row {
                    Row::ArtefactVersion(version) => Some((version.position, version.turn_id)),
                    _ => None,
                })
                .collect()
        }
    }

    #[test]
    fn a_version_is_kept_when_the_content_changes_and_names_the_turn_that_ran() {
        let mut store = store();
        assert!(store.keep("one", "a.txt", "first", 150));
        assert!(!store.keep("one", "a.txt", "first", 160));
        assert!(store.keep("one", "a.txt", "second", 350));
        // Back to what it was before is a change too.
        assert!(store.keep("one", "a.txt", "first", 250));
        assert!(store.keep("two", "a.txt", "first", 150));
        let turn = |id: &str| Some(id.to_string());
        assert_eq!(
            store.versions("one"),
            [(1, turn("old")), (2, turn("new")), (3, turn("new"))]
        );
        assert_eq!(store.versions("two"), [(1, None)]);

        let times = Reader::open(&store.folder)
            .unwrap()
            .newest_versions()
            .unwrap();
        let key = |chat: &str| (chat.to_string(), "a.txt".to_string());
        assert_eq!(times, HashMap::from([(key("one"), 250), (key("two"), 150)]));
    }

    #[test]
    fn the_pages_of_the_list_have_each_artefact_once_with_all_its_versions() {
        let mut store = store();
        for (path, changed_at) in [("a", 9), ("b", 5), ("c", 2), ("b", 1)] {
            assert!(store.keep("one", path, &format!("{path} {changed_at}"), changed_at));
        }
        let mut reader = Reader::open(&store.folder).unwrap();
        let mut pages = Vec::new();
        let mut after = None;
        loop {
            let page = reader.artefacts(after.as_ref(), 2).unwrap();
            let line = |row: &Row| match row {
                Row::Artefact(artefact) => artefact.path.clone(),
                Row::ArtefactVersion(version) => version.id.clone(),
                other => panic!("neither: {other:?}"),
            };
            pages.push(page.rows.iter().map(line).collect::<Vec<String>>());
            let Some(next) = page.next else {
                break;
            };
            after = ListPlace::from_cursor(&next);
        }
        assert_eq!(pages, [vec!["c", "b", "v3", "v2", "v4"], vec!["a", "v1"]]);
    }
}
