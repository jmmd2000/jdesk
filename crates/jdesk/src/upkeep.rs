//! The jobs that run in the background: a sweep each hour, a backup once a day and a full check once a week.

use std::path::PathBuf;
use std::sync::Arc;
use std::time::SystemTime;

use jdesk_store::{ContentStore, DataFolder, Database, MetaKey, run_daily_backup};
use time::OffsetDateTime;

use crate::clock;
use crate::error::HelperError;
use crate::log::Log;

const DAY_MILLISECONDS: i64 = 24 * 60 * 60 * 1000;
const CHECK_EVERY_MILLISECONDS: i64 = 7 * DAY_MILLISECONDS;

pub struct Upkeep {
    pub folder: DataFolder,
    pub backup_folder: PathBuf,
    pub contents: Arc<ContentStore>,
    pub log: Arc<Log>,
}

impl Upkeep {
    /// Runs each job that is due. A failure is logged and tried again next time. It never stops the helper.
    pub fn run(&self, database: &mut Database) {
        match self.contents.sweep(database, SystemTime::now()) {
            Ok(0) => {}
            Ok(count) => self
                .log
                .info(&format!("deleted {count} content files that no row names")),
            Err(error) => self
                .log
                .error(&format!("the sweep of the content files failed: {error}")),
        }
        if let Err(error) = self.back_up_once_a_day(database) {
            self.log.error(&format!("the daily backup failed: {error}"));
            self.record_failure(database, MetaKey::LastBackupFailedAt);
        }
        if let Err(error) = self.check_once_a_week(database) {
            self.log.error(&format!("the weekly check failed: {error}"));
            self.record_failure(database, MetaKey::LastCheckFailedAt);
        }
    }

    fn back_up_once_a_day(&self, database: &mut Database) -> Result<(), HelperError> {
        let now = clock::now_milliseconds();
        let today = OffsetDateTime::now_utc().date();
        let last = database.meta_time(MetaKey::LastBackupAt)?;
        let last_day = last
            .and_then(|time| OffsetDateTime::from_unix_timestamp(time / 1000).ok())
            .map(|time| time.date());
        if last_day == Some(today) {
            return Ok(());
        }

        let target = &self.backup_folder;
        let backup = run_daily_backup(database, &self.contents, &self.folder, target, today)?;
        if !backup.missing.is_empty() {
            self.log.error(&format!(
                "the backup lacks {} content files, because they are gone from the data folder",
                backup.missing.len()
            ));
        }
        database.set_meta_time(MetaKey::LastBackupAt, now)?;
        database.clear_meta(MetaKey::LastBackupFailedAt)?;
        self.log
            .info(&format!("backed up to {}", backup.copy.display()));
        Ok(())
    }

    fn check_once_a_week(&self, database: &Database) -> Result<(), HelperError> {
        let last = database.meta_time(MetaKey::LastCheckAt)?;
        let due =
            last.is_none_or(|time| clock::now_milliseconds() - time >= CHECK_EVERY_MILLISECONDS);
        if !due {
            return Ok(());
        }
        check_database(database)?;
        self.log.info("the weekly check of the database passed");
        Ok(())
    }

    /// Stores the time of a failure for `jdesk status` to show.
    fn record_failure(&self, database: &Database, key: MetaKey) {
        if let Err(error) = database.set_meta_time(key, clock::now_milliseconds()) {
            self.log
                .error(&format!("could not record the failure: {error}"));
        }
    }
}

pub fn check_database(database: &Database) -> Result<(), HelperError> {
    database.check()?;
    database.set_meta_time(MetaKey::LastCheckAt, clock::now_milliseconds())?;
    database.clear_meta(MetaKey::LastCheckFailedAt)?;
    Ok(())
}
