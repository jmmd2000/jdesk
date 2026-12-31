//! The jobs that run in the background: a sweep each hour, a backup once a day and a full check once a week.
//!
//! They run on a thread of their own with a connection of their own, so a chat never waits for one to end.

use std::path::Path;
use std::sync::Arc;
use std::thread;
use std::time::{Duration, SystemTime};

use jdesk_store::{
    ContentStore, DataFolder, Database, MetaKey, Reader, StopSign, run_daily_backup,
};
use time::OffsetDateTime;
use tokio::sync::oneshot;
use tokio::sync::oneshot::error::TryRecvError;

use crate::backups::Backups;
use crate::clock;
use crate::error::HelperError;
use crate::log::Log;

const DAY_MILLISECONDS: i64 = 24 * 60 * 60 * 1000;
const CHECK_EVERY_MILLISECONDS: i64 = 7 * DAY_MILLISECONDS;
/// How long a job may take to stop. One that waits for a slow disk can't look at the sign.
const STOP_LIMIT: Duration = Duration::from_secs(5);

/// Starts the jobs, and stops them with the helper.
pub struct Upkeep {
    jobs: Arc<Jobs>,
    /// Closes when the thread ends. `None` before the first one.
    running: Option<oneshot::Receiver<()>>,
}

/// What the jobs need.
pub struct Jobs {
    pub folder: DataFolder,
    pub backups: Arc<Backups>,
    pub contents: Arc<ContentStore>,
    pub log: Arc<Log>,
    pub stop: StopSign,
}

impl Upkeep {
    pub fn new(jobs: Jobs) -> Upkeep {
        Upkeep {
            jobs: Arc::new(jobs),
            running: None,
        }
    }

    /// Starts the jobs that are due. Does nothing while the last ones still run.
    pub fn start_due_jobs(&mut self) {
        let is_running = self
            .running
            .as_mut()
            .is_some_and(|running| running.try_recv() == Err(TryRecvError::Empty));
        if is_running {
            return;
        }
        let (ended, running) = oneshot::channel();
        let jobs = Arc::clone(&self.jobs);
        // The runtime waits for its own threads when the helper stops, and it does not know this one.
        let started = thread::Builder::new()
            .name("upkeep".to_string())
            .spawn(move || {
                jobs.run();
                drop(ended);
            });
        match started {
            Ok(_) => self.running = Some(running),
            Err(error) => {
                let log = &self.jobs.log;
                log.error(&format!("could not start the upkeep: {error}"));
            }
        }
    }

    /// Stops the jobs. What one leaves half done is done again at its next run.
    pub async fn stop(self) {
        self.jobs.stop.give();
        let Some(running) = self.running else {
            return;
        };
        // It gives an error either way, because the thread sends nothing.
        if tokio::time::timeout(STOP_LIMIT, running).await.is_err() {
            let log = &self.jobs.log;
            log.warn("stopped while a backup or another job in the background still ran");
        }
    }
}

impl Jobs {
    /// Runs each job that is due. A failure is logged and tried again next time. It never stops the helper.
    fn run(&self) {
        let is_asked = self.backups.take_asked();
        let mut database = match Database::open_for_upkeep(&self.folder, &self.stop) {
            Ok(database) => database,
            Err(error) => {
                self.log
                    .error(&format!("could not open the database: {error}"));
                self.backups.finish(Some(error.to_string()));
                return;
            }
        };
        let database = &mut database;
        match self.contents.sweep(database, SystemTime::now(), &self.stop) {
            Ok(0) => {}
            Ok(count) => self
                .log
                .info(&format!("deleted {count} content files that no row names")),
            Err(_) if self.stop.is_given() => return,
            Err(error) => self
                .log
                .error(&format!("the sweep of the content files failed: {error}")),
        }
        if let Err(error) = self.back_up_if_due(database, is_asked) {
            if self.stop.is_given() {
                return;
            }
            self.log.error(&format!("the backup failed: {error}"));
            self.record_failure(database, MetaKey::LastBackupFailedAt);
            self.backups.finish(Some(error.to_string()));
        }
        if let Err(error) = self.check_once_a_week(database) {
            if self.stop.is_given() {
                return;
            }
            self.log.error(&format!("the weekly check failed: {error}"));
            self.record_failure(database, MetaKey::LastCheckFailedAt);
        }
    }

    /// Makes the first backup of the day, unless the daily one is off, or one that the user asked for.
    fn back_up_if_due(&self, database: &mut Database, is_asked: bool) -> Result<(), HelperError> {
        let reader = Reader::open(&self.folder)?;
        let is_on = reader.settings()?.backup.is_on;
        if !is_asked && (!is_on || has_backup_of_today(database)?) {
            return Ok(());
        }
        self.backups.start();
        let target = self.backups.folder(&reader)?;
        if !self.backups.is_there(&target) {
            return Err(HelperError::NoBackupFolder(target));
        }
        self.back_up(database, &target)?;
        // Another folder was chosen meanwhile, and that one has no backup yet.
        if self.backups.folder(&reader)? == target {
            database.set_meta_time(MetaKey::LastBackupAt, clock::now_milliseconds())?;
            database.clear_meta(MetaKey::LastBackupFailedAt)?;
        }
        self.backups.finish(None);
        Ok(())
    }

    fn back_up(&self, database: &mut Database, target: &Path) -> Result<(), HelperError> {
        let today = OffsetDateTime::now_utc().date();
        let backup = run_daily_backup(
            database,
            &self.contents,
            &self.folder,
            target,
            today,
            &self.stop,
        )?;
        if !backup.missing.is_empty() {
            self.log.error(&format!(
                "the backup lacks {} content files, because they are gone from the data folder",
                backup.missing.len()
            ));
        }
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

fn has_backup_of_today(database: &Database) -> Result<bool, HelperError> {
    let last = database.meta_time(MetaKey::LastBackupAt)?;
    let last = last.and_then(|time| OffsetDateTime::from_unix_timestamp(time / 1000).ok());
    let today = OffsetDateTime::now_utc().date();
    Ok(last.is_some_and(|time| time.date() == today))
}

pub fn check_database(database: &Database) -> Result<(), HelperError> {
    database.check()?;
    database.set_meta_time(MetaKey::LastCheckAt, clock::now_milliseconds())?;
    database.clear_meta(MetaKey::LastCheckFailedAt)?;
    Ok(())
}
