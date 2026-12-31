//! Copies of the database: one before each risky change, and one a day.

use std::fs::{self, File};
use std::path::{Path, PathBuf};

use rusqlite::backup::{Backup, StepResult};
use rusqlite::{Connection, OpenFlags, Transaction, TransactionBehavior};
use time::{Date, Month};

use crate::backup_content::{copy_new_files, delete_old_files, forget_files};
use crate::database::check_connection;
use crate::folders::DATABASE;
use crate::{ContentStore, DataFolder, Database, StopSign, StoreError};

const COPIES_BEFORE_CHANGE: usize = 3;
const DAILY_COPIES: usize = 3;
/// How much of the database is copied at once, in pages of 4 KB.
const PAGES_AT_ONCE: i32 = 256;

/// Copies the open database to `target` with SQLite's online backup, then checks the copy.
/// `target` appears only once the copy is whole. Other connections can write meanwhile.
fn copy_database(source: &Connection, target: &Path, stop: &StopSign) -> Result<(), StoreError> {
    let partial = target.with_extension("partial");
    if partial.exists() {
        fs::remove_file(&partial).map_err(StoreError::io("delete", &partial))?;
    }

    let mut copy = Connection::open(&partial)?;
    stop.watch(&mut copy)?;
    // SQLite starts the copy again after each write of another connection, unless the source holds on to one snapshot.
    // A snapshot begins with its first read.
    let snapshot = Transaction::new_unchecked(source, TransactionBehavior::Deferred)?;
    snapshot.query_row("SELECT COUNT(*) FROM sqlite_schema", [], |_| Ok(()))?;
    let backup = Backup::new(&snapshot, &mut copy)?;
    while backup.step(PAGES_AT_ONCE)? != StepResult::Done {
        stop.pause()?;
    }
    drop(backup);
    drop(snapshot);
    check_connection(&copy)?;
    drop(copy);

    fs::rename(&partial, target).map_err(StoreError::io("rename", &partial))
}

/// Copies the database inside the data folder before a change that could damage it, such as a migration.
/// Keeps the last three copies. Their names start with a number that goes up by one each time.
pub(crate) fn copy_before_change(
    source: &Connection,
    folder: &DataFolder,
    reason: &str,
) -> Result<PathBuf, StoreError> {
    let directory = folder.backups().join("before-change");
    fs::create_dir_all(&directory).map_err(StoreError::io("create", &directory))?;

    let mut numbers = numbered_copies(&directory)?;
    let next = numbers.last().map_or(1, |(number, _)| number + 1);
    let target = directory.join(format!("{next:06}-{reason}.sqlite"));
    copy_database(source, &target, &StopSign::default())?;
    numbers.push((next, target.clone()));

    let surplus = numbers.len().saturating_sub(COPIES_BEFORE_CHANGE);
    for (_, path) in numbers.iter().take(surplus) {
        fs::remove_file(path).map_err(StoreError::io("delete", path))?;
    }
    Ok(target)
}

/// Copies the database in the data folder at `root` before another version of jdesk opens it. A helper can be running on
/// it. `None` when there is no database.
pub fn copy_before_update(root: &Path) -> Result<Option<PathBuf>, StoreError> {
    if !root.join(DATABASE).is_file() {
        return Ok(None);
    }
    let folder = DataFolder::open(root)?;
    // `Database::open` would bring the schema up to date.
    let connection =
        Connection::open_with_flags(folder.database_file(), OpenFlags::SQLITE_OPEN_READ_WRITE)?;
    copy_before_change(&connection, &folder, "update").map(Some)
}

/// The copies in `directory` with the number each name starts with, lowest first.
fn numbered_copies(directory: &Path) -> Result<Vec<(u32, PathBuf)>, StoreError> {
    let mut copies = Vec::new();
    for entry in fs::read_dir(directory).map_err(StoreError::io("list", directory))? {
        let path = entry.map_err(StoreError::io("list", directory))?.path();
        let name = path
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or_default();
        let number = name
            .split('-')
            .next()
            .and_then(|digits| digits.parse::<u32>().ok());
        if let (Some(number), true) = (number, name.ends_with(".sqlite")) {
            copies.push((number, path));
        }
    }
    copies.sort();
    Ok(copies)
}

/// What a daily backup made.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DailyBackup {
    /// The copy of the database.
    pub copy: PathBuf,
    /// The content files that its rows name and that are not in the data folder any more.
    pub missing: Vec<String>,
}

/// Makes today's copy of the database in `target`, with the content files its rows name, then deletes the copies the
/// keep rule drops. The content goes first, so every copy of the database there can be restored in full.
///
/// The copy is made and checked inside the data folder first, because `target` may be on a Windows drive,
/// where SQLite's own file locking can't be trusted.
///
/// Other connections can write meanwhile. Once the sign is given it fails, and the next backup starts again.
pub fn run_daily_backup(
    database: &mut Database,
    contents: &ContentStore,
    folder: &DataFolder,
    target: &Path,
    today: Date,
    stop: &StopSign,
) -> Result<DailyBackup, StoreError> {
    fs::create_dir_all(target).map_err(StoreError::io("create", target))?;
    if daily_copies(target)?.is_empty() {
        forget_files(database, target)?;
    }

    let staging = folder.backups().join("staging.sqlite");
    copy_database(&database.connection, &staging, stop)?;
    let missing = copy_new_files(database, contents, &staging, target, today, stop)?;

    let copy = target.join(format!("{today}.sqlite"));
    let partial = copy.with_extension("partial");
    let mut whole = File::open(&staging).map_err(StoreError::io("open", &staging))?;
    if let Err(error) = stop.copy_file(&mut whole, &partial) {
        // The next backup may have another date, and would leave it.
        let _ = fs::remove_file(&partial);
        return Err(error);
    }
    fs::rename(&partial, &copy).map_err(StoreError::io("rename", &partial))?;
    fs::remove_file(&staging).map_err(StoreError::io("delete", &staging))?;

    for date in copies_to_delete(daily_copies(target)?) {
        let old = target.join(format!("{date}.sqlite"));
        fs::remove_file(&old).map_err(StoreError::io("delete", &old))?;
    }
    if let Some(oldest) = daily_copies(target)?.into_iter().min() {
        delete_old_files(database, target, oldest, stop)?;
    }
    Ok(DailyBackup { copy, missing })
}

/// The dates of the daily copies in `directory`. A file with any other kind of name is left alone.
pub(crate) fn daily_copies(directory: &Path) -> Result<Vec<Date>, StoreError> {
    let mut dates = Vec::new();
    for entry in fs::read_dir(directory).map_err(StoreError::io("list", directory))? {
        let path = entry.map_err(StoreError::io("list", directory))?.path();
        let name = path
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or_default();
        if let Some(date) = name.strip_suffix(".sqlite").and_then(parse_date) {
            dates.push(date);
        }
    }
    Ok(dates)
}

/// Whether a file's name is that of a daily copy: `2026-12-31.sqlite`, or `2026-12-31.partial` for one half made.
pub fn is_daily_copy(name: &str) -> bool {
    name.strip_suffix(".sqlite")
        .or_else(|| name.strip_suffix(".partial"))
        .and_then(parse_date)
        .is_some()
}

/// Reads a date written as `2026-12-31`, and in no other way.
fn parse_date(text: &str) -> Option<Date> {
    let mut parts = text.split('-');
    let year: i32 = parts.next()?.parse().ok()?;
    let month: u8 = parts.next()?.parse().ok()?;
    let day: u8 = parts.next()?.parse().ok()?;
    if parts.next().is_some() {
        return None;
    }
    let date = Date::from_calendar_date(year, Month::try_from(month).ok()?, day).ok()?;
    (date.to_string() == text).then_some(date)
}

/// Picks the daily copies to delete.
///
/// Kept: the three newest, and one weekly copy. The weekly copy is the earliest copy
/// of the most recent week that has a copy older than those three. It is between
/// three and ten days older than the newest copy when a backup runs every day.
fn copies_to_delete(mut dates: Vec<Date>) -> Vec<Date> {
    dates.sort();
    dates.dedup();
    dates.reverse();
    if dates.len() <= DAILY_COPIES {
        return Vec::new();
    }

    let older = dates.split_off(DAILY_COPIES);
    let week_of = |date: &Date| (date.to_iso_week_date().0, date.iso_week());
    let newest_week = week_of(&older[0]);
    let weekly = older
        .iter()
        .filter(|date| week_of(date) == newest_week)
        .min()
        .copied();

    older
        .into_iter()
        .filter(|date| Some(*date) != weekly)
        .collect()
}

#[cfg(test)]
mod tests {
    use proptest::prelude::*;

    use std::sync::atomic::{AtomicBool, Ordering};
    use std::thread;
    use std::time::{Duration, SystemTime};

    use jdesk_core::record::Table;
    use serde_json::json;

    use super::*;
    use crate::MetaKey;
    use crate::content::{NAMED_HASHES, hashes, path_of_hash};
    use crate::testing::{chat, patch, segment, tool_call, turn};

    fn date(text: &str) -> Date {
        parse_date(text).unwrap()
    }

    fn test_folder(parent: &tempfile::TempDir) -> DataFolder {
        DataFolder::open(&parent.path().join("jdesk_test")).unwrap()
    }

    #[test]
    fn only_the_exact_name_of_a_daily_copy_counts_as_one() {
        for name in ["2026-12-31.sqlite", "2026-01-02.partial"] {
            assert!(is_daily_copy(name), "{name}");
        }
        for name in [
            "photos.sqlite",
            "2026.sqlite",
            "2026-1-2.sqlite",
            "+2026-01-02.sqlite",
            "2026-02-30.sqlite",
            "2026-12-31-notes.sqlite",
            "2026-12-31.sqlite.old",
            "2026-12-31",
        ] {
            assert!(!is_daily_copy(name), "{name}");
        }
    }

    #[test]
    fn keeps_three_or_fewer_copies() {
        let dates = vec![date("2026-12-29"), date("2026-12-30"), date("2026-12-31")];
        assert_eq!(copies_to_delete(dates), Vec::new());
    }

    #[test]
    fn keeps_the_three_newest_and_the_first_of_an_older_week() {
        // 2026-12-21 is a Monday. The three newest are the 31st, 30th and 29th.
        let dates = [
            "2026-12-21",
            "2026-12-22",
            "2026-12-27",
            "2026-12-28",
            "2026-12-29",
            "2026-12-30",
            "2026-12-31",
        ];
        let deleted = copies_to_delete(dates.iter().map(|text| date(text)).collect());
        // The 28th is a Monday and starts the newest older week, so it is the weekly copy.
        assert_eq!(
            deleted,
            vec![date("2026-12-27"), date("2026-12-22"), date("2026-12-21")]
        );
    }

    #[test]
    fn a_week_with_no_monday_copy_still_gives_a_weekly_copy() {
        let dates = [
            "2026-12-22",
            "2026-12-23",
            "2026-12-29",
            "2026-12-30",
            "2026-12-31",
        ];
        let deleted = copies_to_delete(dates.iter().map(|text| date(text)).collect());
        assert_eq!(deleted, vec![date("2026-12-23")]);
    }

    #[test]
    fn a_daily_backup_keeps_an_older_copy_as_the_days_pass() {
        let mut kept: Vec<Date> = Vec::new();
        let mut day = date("2026-11-01");
        for _ in 0..60 {
            kept.push(day);
            let deleted = copies_to_delete(kept.clone());
            kept.retain(|date| !deleted.contains(date));
            if kept.len() == 4 {
                let newest = *kept.iter().max().unwrap();
                let oldest = *kept.iter().min().unwrap();
                let age = (newest - oldest).whole_days();
                assert!((3..=10).contains(&age), "the weekly copy is {age} days old");
            }
            day = day.next_day().unwrap();
        }
        assert_eq!(kept.len(), 4);
    }

    proptest! {
        #[test]
        fn never_deletes_the_three_newest_and_keeps_at_most_four(offsets in proptest::collection::vec(0u16..400, 0..40)) {
            let start = date("2026-01-01");
            let mut dates: Vec<Date> = offsets.iter().map(|offset| start + time::Duration::days(i64::from(*offset))).collect();
            let deleted = copies_to_delete(dates.clone());

            dates.sort();
            dates.dedup();
            let kept: Vec<Date> = dates.iter().copied().filter(|date| !deleted.contains(date)).collect();
            prop_assert!(kept.len() <= 4);
            prop_assert_eq!(kept.len(), dates.len().min(4));
            for newest in dates.iter().rev().take(3) {
                prop_assert!(kept.contains(newest));
            }
        }
    }

    #[test]
    fn a_daily_backup_can_be_opened_and_holds_the_data() {
        let parent = tempfile::tempdir().unwrap();
        let folder = test_folder(&parent);
        let mut database = Database::open(&folder).unwrap();
        let contents = ContentStore::new(&folder);
        database.set_meta_time(MetaKey::LastCheckAt, 1234).unwrap();

        // A space in the path, as a Windows folder may have one.
        let target = parent.path().join("jdesk backups");
        let backup = run_daily_backup(
            &mut database,
            &contents,
            &folder,
            &target,
            date("2026-12-31"),
            &StopSign::default(),
        )
        .unwrap();

        assert_eq!(backup.copy, target.join("2026-12-31.sqlite"));
        let restored = Connection::open(&backup.copy).unwrap();
        let value: String = restored
            .query_row(
                "SELECT value FROM meta WHERE key = 'last_check_at'",
                [],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(value, "1234");
        assert!(!folder.backups().join("staging.sqlite").exists());
    }

    #[test]
    fn a_second_backup_on_one_day_replaces_the_first() {
        let parent = tempfile::tempdir().unwrap();
        let folder = test_folder(&parent);
        let mut database = Database::open(&folder).unwrap();
        let contents = ContentStore::new(&folder);
        let target = parent.path().join("backups");

        run_daily_backup(
            &mut database,
            &contents,
            &folder,
            &target,
            date("2026-12-31"),
            &StopSign::default(),
        )
        .unwrap();
        run_daily_backup(
            &mut database,
            &contents,
            &folder,
            &target,
            date("2026-12-31"),
            &StopSign::default(),
        )
        .unwrap();
        assert_eq!(fs::read_dir(&target).unwrap().count(), 1);
    }

    #[test]
    fn a_daily_backup_deletes_old_copies_and_leaves_other_files() {
        let parent = tempfile::tempdir().unwrap();
        let folder = test_folder(&parent);
        let mut database = Database::open(&folder).unwrap();
        let contents = ContentStore::new(&folder);
        let target = parent.path().join("backups");
        fs::create_dir_all(&target).unwrap();
        fs::write(target.join("notes.txt"), "keep").unwrap();

        for day in [
            "2026-12-21",
            "2026-12-22",
            "2026-12-28",
            "2026-12-29",
            "2026-12-30",
            "2026-12-31",
        ] {
            run_daily_backup(
                &mut database,
                &contents,
                &folder,
                &target,
                date(day),
                &StopSign::default(),
            )
            .unwrap();
        }

        let mut names: Vec<String> = fs::read_dir(&target)
            .unwrap()
            .map(|entry| entry.unwrap().file_name().into_string().unwrap())
            .collect();
        names.sort();
        assert_eq!(
            names,
            [
                "2026-12-28.sqlite",
                "2026-12-29.sqlite",
                "2026-12-30.sqlite",
                "2026-12-31.sqlite",
                "notes.txt"
            ]
        );
    }

    /// The daily backups of a chat with one tool call, whose output is another text each day.
    struct Days {
        _parent: tempfile::TempDir,
        folder: DataFolder,
        database: Database,
        contents: ContentStore,
        target: PathBuf,
    }

    impl Days {
        fn new() -> Days {
            let parent = tempfile::tempdir().unwrap();
            let folder = test_folder(&parent);
            let mut database = Database::open(&folder).unwrap();
            let rows = [
                chat("one", 1),
                segment("s", "one", 1),
                turn("t", "s", 1),
                tool_call("c", "one", "t", 1),
            ];
            database.write(&rows).unwrap();
            Days {
                contents: ContentStore::new(&folder),
                target: parent.path().join("jdesk backups"),
                _parent: parent,
                folder,
                database,
            }
        }

        /// Names the text in the tool call, and gives its hash.
        fn say(&mut self, text: &str) -> String {
            let hash = self
                .contents
                .save(&self.database, text.as_bytes(), 1)
                .unwrap();
            let row = patch(Table::ToolCall, "c", json!({ "output_hash": hash }));
            self.database.write(&[row]).unwrap();
            hash
        }

        fn back_up(&mut self, day: &str) -> DailyBackup {
            let (contents, folder) = (&self.contents, &self.folder);
            run_daily_backup(
                &mut self.database,
                contents,
                folder,
                &self.target,
                date(day),
                &StopSign::default(),
            )
            .unwrap()
        }

        /// Every hash that the kept copies name has its file in the backup folder.
        fn assert_every_copy_restores(&self) {
            for day in daily_copies(&self.target).unwrap() {
                let copy = Connection::open(self.target.join(format!("{day}.sqlite"))).unwrap();
                for hash in hashes(&copy, NAMED_HASHES, []).unwrap() {
                    let file = path_of_hash(&self.target.join("content"), &hash);
                    let bytes = fs::read(&file).unwrap_or_else(|_| panic!("{day} lacks {hash}"));
                    assert_eq!(bytes, self.contents.read(&hash).unwrap());
                }
            }
        }

        fn has(&self, hash: &str) -> bool {
            path_of_hash(&self.target.join("content"), hash).exists()
        }
    }

    #[test]
    fn a_content_file_is_backed_up_once_and_goes_with_the_last_copy_that_names_it() {
        let mut days = Days::new();
        let first = days.say("first");
        days.back_up("2026-12-21");
        let second = days.say("second");
        for day in ["2026-12-22", "2026-12-28", "2026-12-29"] {
            // A copy that is there is not made again.
            let file = path_of_hash(&days.target.join("content"), &second);
            if file.exists() {
                File::options()
                    .append(true)
                    .open(&file)
                    .unwrap()
                    .set_modified(SystemTime::UNIX_EPOCH)
                    .unwrap();
            }
            days.back_up(day);
            days.assert_every_copy_restores();
        }
        let file = path_of_hash(&days.target.join("content"), &second);
        let modified = fs::metadata(&file).unwrap().modified().unwrap();
        assert_eq!(modified, SystemTime::UNIX_EPOCH);
        // The copy of the 21st is the weekly one still.
        assert!(days.has(&first));

        let third = days.say("third");
        for day in ["2026-12-30", "2026-12-31", "2027-01-01"] {
            days.back_up(day);
            days.assert_every_copy_restores();
        }
        assert_eq!((days.has(&first), days.has(&third)), (false, true));
    }

    #[test]
    fn a_new_or_emptied_backup_folder_gets_every_file() {
        let mut days = Days::new();
        days.say("first");
        days.back_up("2026-12-30");
        fs::remove_dir_all(&days.target).unwrap();
        days.back_up("2026-12-31");
        days.assert_every_copy_restores();
    }

    #[test]
    fn a_missing_content_file_is_named_and_the_backup_is_still_made() {
        let mut days = Days::new();
        let lost = days.say("lost");
        fs::remove_file(days.contents.path(&lost)).unwrap();
        let backup = days.back_up("2026-12-31");
        assert_eq!(backup.missing, [lost]);
        assert!(backup.copy.exists());
        // It is copied if it comes back.
        days.say("lost");
        assert_eq!(days.back_up("2026-12-31").missing, Vec::<String>::new());
        days.assert_every_copy_restores();
    }

    #[test]
    fn a_backup_and_a_chat_write_at_the_same_time() {
        let mut days = Days::new();
        // Several times what one step of the backup copies.
        let text = "a".repeat(200 * 1024);
        for number in 0..40 {
            let row = patch(
                Table::Chat,
                &format!("large-{number}"),
                json!({ "folder": text, "origin": "jdesk", "created_at": 1, "last_activity_at": 1 }),
            );
            days.database.write(&[row]).unwrap();
        }
        for number in 0..60 {
            days.contents
                .save(&days.database, format!("{number}").as_bytes(), 1)
                .unwrap();
        }
        days.say("named");

        let stop = StopSign::default();
        let mut upkeep = Database::open_for_upkeep(&days.folder, &stop).unwrap();
        let is_over = AtomicBool::new(false);
        let (contents, folder, target) = (&days.contents, &days.folder, &days.target);
        let live = &mut days.database;
        thread::scope(|scope| {
            scope.spawn(|| {
                while !is_over.load(Ordering::Relaxed) {
                    live.write(&[chat("one", 2)]).unwrap();
                    thread::sleep(Duration::from_millis(2));
                }
            });
            let backup = run_daily_backup(
                &mut upkeep,
                contents,
                folder,
                target,
                date("2026-12-31"),
                &stop,
            );
            let later = SystemTime::now() + Duration::from_secs(2 * 60 * 60);
            let swept = contents.sweep(&mut upkeep, later, &stop);
            is_over.store(true, Ordering::Relaxed);
            backup.unwrap();
            assert_eq!(swept.unwrap(), 60);
        });
        days.assert_every_copy_restores();
    }

    #[test]
    fn keeps_three_copies_before_a_change() {
        let parent = tempfile::tempdir().unwrap();
        let folder = test_folder(&parent);
        let database = Database::open(&folder).unwrap();

        for _ in 0..5 {
            copy_before_change(&database.connection, &folder, "migration").unwrap();
        }

        let copies = numbered_copies(&folder.backups().join("before-change")).unwrap();
        let numbers: Vec<u32> = copies.iter().map(|(number, _)| *number).collect();
        assert_eq!(numbers, [3, 4, 5]);
    }
}
