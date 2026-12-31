//! Copies of the database: one before each risky change, and one a day.

use std::fs;
use std::path::{Path, PathBuf};
use std::time::Duration;

use rusqlite::Connection;
use rusqlite::backup::Backup;
use time::{Date, Month};

use crate::database::check_connection;
use crate::{DataFolder, Database, StoreError};

const COPIES_BEFORE_CHANGE: usize = 3;
const DAILY_COPIES: usize = 3;

/// Copies the open database to `target` with SQLite's online backup, then checks the copy.
/// `target` appears only once the copy is whole.
fn copy_database(source: &Connection, target: &Path) -> Result<(), StoreError> {
    let partial = target.with_extension("partial");
    if partial.exists() {
        fs::remove_file(&partial).map_err(StoreError::io("delete", &partial))?;
    }

    let mut copy = Connection::open(&partial)?;
    Backup::new(source, &mut copy)?.run_to_completion(256, Duration::from_millis(5), None)?;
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
    copy_database(source, &target)?;
    numbers.push((next, target.clone()));

    let surplus = numbers.len().saturating_sub(COPIES_BEFORE_CHANGE);
    for (_, path) in numbers.iter().take(surplus) {
        fs::remove_file(path).map_err(StoreError::io("delete", path))?;
    }
    Ok(target)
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

/// Makes today's copy of the database in `target`, then deletes the copies the keep rule drops.
/// The copy is made and checked inside the data folder first, because `target` may be on a Windows drive,
/// where SQLite's own file locking can't be trusted.
pub fn run_daily_backup(
    database: &Database,
    folder: &DataFolder,
    target: &Path,
    today: Date,
) -> Result<PathBuf, StoreError> {
    fs::create_dir_all(target).map_err(StoreError::io("create", target))?;

    let staging = folder.backups().join("staging.sqlite");
    copy_database(&database.connection, &staging)?;

    let copy = target.join(format!("{today}.sqlite"));
    let partial = copy.with_extension("partial");
    fs::copy(&staging, &partial).map_err(StoreError::io("copy to", &partial))?;
    fs::rename(&partial, &copy).map_err(StoreError::io("rename", &partial))?;
    fs::remove_file(&staging).map_err(StoreError::io("delete", &staging))?;

    for date in copies_to_delete(daily_copies(target)?) {
        let old = target.join(format!("{date}.sqlite"));
        fs::remove_file(&old).map_err(StoreError::io("delete", &old))?;
    }
    Ok(copy)
}

/// The dates of the daily copies in `directory`. A file with any other kind of name is left alone.
fn daily_copies(directory: &Path) -> Result<Vec<Date>, StoreError> {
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

    use super::*;
    use crate::MetaKey;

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
        let database = Database::open(&folder).unwrap();
        database.set_meta_time(MetaKey::LastCheckAt, 1234).unwrap();

        // A space in the path, as a Windows folder may have one.
        let target = parent.path().join("jdesk backups");
        let copy = run_daily_backup(&database, &folder, &target, date("2026-12-31")).unwrap();

        assert_eq!(copy, target.join("2026-12-31.sqlite"));
        let restored = Connection::open(&copy).unwrap();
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
        let database = Database::open(&folder).unwrap();
        let target = parent.path().join("backups");

        run_daily_backup(&database, &folder, &target, date("2026-12-31")).unwrap();
        run_daily_backup(&database, &folder, &target, date("2026-12-31")).unwrap();
        assert_eq!(fs::read_dir(&target).unwrap().count(), 1);
    }

    #[test]
    fn a_daily_backup_deletes_old_copies_and_leaves_other_files() {
        let parent = tempfile::tempdir().unwrap();
        let folder = test_folder(&parent);
        let database = Database::open(&folder).unwrap();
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
            run_daily_backup(&database, &folder, &target, date(day)).unwrap();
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
