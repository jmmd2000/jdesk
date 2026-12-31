//! Times a backup and a restore of a record as large as years of use would make it.

use std::fs;
use std::path::Path;
use std::time::{Duration, Instant, SystemTime};

use serde_json::{Map, Value, json};
use time::{Date, Month};

use crate::backup::run_daily_backup;
use crate::content::{NAMED_HASHES, add_row, hash_of, hashes, path_of_hash};
use crate::sizes::folder_bytes;
use crate::testing::{chat, folder, message, segment, tool_call, turn};
use crate::write::LARGEST_WRITE;
use crate::{ContentStore, DataFolder, Database, StopSign};

const CALLS: i64 = 20_000;
const MESSAGES: i64 = 120_000;
const FILE_BYTES: usize = 150 * 1024;

/// A text of this length that no other number gives.
fn text(number: i64, bytes: usize) -> String {
    let line = format!("Line of the made-up text {number}.\n");
    let mut text = line.repeat(bytes / line.len() + 1);
    text.truncate(bytes);
    text
}

/// Writes the tool calls with one content file each, and then the messages.
fn fill(database: &mut Database, data: &DataFolder) {
    let parents = [chat("one", 1), segment("s", "one", 1), turn("t", "s", 1)];
    database.write(&parents).unwrap();
    let mut rows = Vec::new();
    for number in 0..CALLS {
        let bytes = text(number, FILE_BYTES).into_bytes();
        let hash = hash_of(&bytes);
        let file = path_of_hash(&data.content(), &hash);
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        fs::write(file, &bytes).unwrap();
        add_row(database, &hash, bytes.len() as u64, 1).unwrap();
        let mut row = tool_call(&format!("c-{number}"), "one", "t", number);
        let fields: Map<String, Value> = Map::from_iter([
            ("output_hash".to_string(), json!(hash)),
            ("output_preview".to_string(), json!(text(number, 4096))),
        ]);
        row.fields.extend(fields);
        rows.push(row);
    }
    for number in 0..MESSAGES {
        let mut row = message(&format!("m-{number}"), "one", "t", CALLS + number);
        row.fields
            .insert("text".to_string(), json!(text(number, 8 * 1024)));
        rows.push(row);
    }
    for some in rows.chunks(LARGEST_WRITE) {
        database.write(some).unwrap();
    }
}

fn copy_folder(from: &Path, to: &Path) {
    fs::create_dir_all(to).unwrap();
    for entry in fs::read_dir(from).unwrap() {
        let path = entry.unwrap().path();
        let target = to.join(path.file_name().unwrap());
        if path.is_dir() {
            copy_folder(&path, &target);
        } else {
            fs::copy(&path, &target).unwrap();
        }
    }
}

fn timed<Done>(name: &str, work: impl FnOnce() -> Done) -> Done {
    let start = Instant::now();
    let done = work();
    println!("{name}: {:.1} s", start.elapsed().as_secs_f64());
    done
}

#[test]
#[ignore = "it writes about 10 GB and takes minutes"]
fn the_oldest_copy_of_a_large_record_restores_in_full_after_a_deletion() {
    let parent = tempfile::tempdir().unwrap();
    let data = folder(&parent);
    let target = parent.path().join("backup");
    let contents = ContentStore::new(&data);
    let mut database = Database::open(&data).unwrap();
    timed("fill", || fill(&mut database, &data));
    let megabytes = |bytes: u64| bytes / (1024 * 1024);
    println!(
        "database: {} MB, content: {} MB in {CALLS} files",
        megabytes(fs::metadata(data.database_file()).unwrap().len()),
        megabytes(folder_bytes(&data.content()).unwrap())
    );

    let back_up = |database: &mut Database, day: u8| {
        let date = Date::from_calendar_date(2026, Month::December, day).unwrap();
        let stop = StopSign::default();
        let backup = timed(&format!("backup of day {day}"), || {
            run_daily_backup(database, &contents, &data, &target, date, &stop).unwrap()
        });
        assert_eq!(backup.missing, Vec::<String>::new());
        backup.copy
    };
    let oldest = back_up(&mut database, 28);
    // Half of the calls go, and with them their files in the data folder.
    database
        .connection
        .execute("DELETE FROM tool_call WHERE position < ?1", [CALLS / 2])
        .unwrap();
    let later = SystemTime::now() + Duration::from_secs(2 * 60 * 60);
    let swept = timed("sweep", || {
        contents.sweep(&mut database, later, &StopSign::default())
    });
    assert_eq!(swept.unwrap() as i64, CALLS / 2);
    back_up(&mut database, 29);
    back_up(&mut database, 30);

    let restored = DataFolder::open(&parent.path().join("restored_test")).unwrap();
    timed("restore of the oldest copy", || {
        fs::copy(&oldest, restored.database_file()).unwrap();
        copy_folder(&target.join("content"), &restored.content());
    });
    let database = Database::open(&restored).unwrap();
    timed("check of the restored database and files", || {
        database.check().unwrap();
        let named = hashes(&database.connection, NAMED_HASHES, []).unwrap();
        assert_eq!(named.len() as i64, CALLS);
        for hash in named {
            let bytes = fs::read(path_of_hash(&restored.content(), &hash)).unwrap();
            assert_eq!(hash_of(&bytes), hash);
        }
    });
    let count = |sql: &str| -> i64 {
        database
            .connection
            .query_row(sql, [], |row| row.get(0))
            .unwrap()
    };
    assert_eq!(count("SELECT COUNT(*) FROM tool_call"), CALLS);
    assert_eq!(count("SELECT COUNT(*) FROM message"), MESSAGES);
}
