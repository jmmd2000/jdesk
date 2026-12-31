//! `jdesk serve`: the helper's start-up, its upkeep and its clean stop.

use std::path::Path;
use std::time::Duration;

use jdesk_store::{DataFolder, Database, MetaKey, run_daily_backup};
use time::OffsetDateTime;
use tokio::signal::unix::{SignalKind, signal};

use crate::clock;
use crate::config::Config;
use crate::crash;
use crate::environment::{self, Source};
use crate::error::HelperError;
use crate::lock::InstanceLock;
use crate::log::Log;

const LOG_LIMIT_BYTES: u64 = 5 * 1024 * 1024;
const SHELL_LIMIT: Duration = Duration::from_secs(20);
/// The programs the agents need. A missing one is reported, and the helper still starts.
const PROGRAMS: [&str; 2] = ["node", "agy"];
const UPKEEP_EVERY: Duration = Duration::from_secs(60 * 60);
const DAY_MILLISECONDS: i64 = 24 * 60 * 60 * 1000;
const CHECK_EVERY_MILLISECONDS: i64 = 7 * DAY_MILLISECONDS;

/// Runs the helper until it is told to stop with SIGTERM or SIGINT.
pub async fn serve(config: Config) -> Result<(), HelperError> {
    let folder = DataFolder::open(&config.data)?;
    let log = Log::open(&folder.logs(), LOG_LIMIT_BYTES)?;
    crash::record_panics_in(folder.crashes());
    let _lock = InstanceLock::take(&folder.root().join("helper.lock"))?;

    let database = Database::open(&folder)?;
    if database.meta_time(MetaKey::RunningSince)?.is_some() {
        log.warn("the last run did not stop cleanly, so the database is being checked");
        check_database(&database)?;
    }
    database.set_meta_time(MetaKey::RunningSince, clock::now_milliseconds())?;

    let (login_environment, source) = environment::read(
        &config.shell,
        SHELL_LIMIT,
        &folder.root().join("environment.json"),
    )
    .await;
    match source {
        Source::Shell => {}
        Source::LastGood => log.warn("the login shell did not answer, so its last good environment is in use"),
        Source::Own => log.warn("the login shell did not answer and no earlier environment is kept, so agents may not be found"),
    }
    for program in PROGRAMS {
        match login_environment.find_program(program) {
            Some(path) => log.info(&format!("found {program} at {}", path.display())),
            None => log.warn(&format!("{program} is not on the login shell's PATH")),
        }
    }

    let backup_folder = config
        .backup
        .clone()
        .unwrap_or_else(|| folder.backups().join("daily"));
    log.info(&format!(
        "ready: version {}, data in {}",
        env!("CARGO_PKG_VERSION"),
        folder.root().display()
    ));

    let mut terminate = signal(SignalKind::terminate()).map_err(HelperError::Runtime)?;
    let mut interrupt = signal(SignalKind::interrupt()).map_err(HelperError::Runtime)?;
    let mut upkeep = tokio::time::interval(UPKEEP_EVERY);
    loop {
        tokio::select! {
            _ = terminate.recv() => break,
            _ = interrupt.recv() => break,
            _ = upkeep.tick() => run_upkeep(&database, &folder, &backup_folder, &log),
        }
    }

    database.clear_meta(MetaKey::RunningSince)?;
    log.info("stopped");
    Ok(())
}

/// The jobs that run in the background: a backup once a day and a full check once a week.
/// A failure is logged and tried again at the next upkeep. It never stops the helper.
fn run_upkeep(database: &Database, folder: &DataFolder, backup_folder: &Path, log: &Log) {
    if let Err(error) = back_up_once_a_day(database, folder, backup_folder, log) {
        log.error(&format!("the daily backup failed: {error}"));
    }
    if let Err(error) = check_once_a_week(database, log) {
        log.error(&format!("the weekly check failed: {error}"));
    }
}

fn back_up_once_a_day(
    database: &Database,
    folder: &DataFolder,
    backup_folder: &Path,
    log: &Log,
) -> Result<(), HelperError> {
    let now = clock::now_milliseconds();
    let today = OffsetDateTime::now_utc().date();
    let last = database.meta_time(MetaKey::LastBackupAt)?;
    let last_day = last
        .and_then(|time| OffsetDateTime::from_unix_timestamp(time / 1000).ok())
        .map(|time| time.date());
    if last_day == Some(today) {
        return Ok(());
    }

    let copy = run_daily_backup(database, folder, backup_folder, today)?;
    database.set_meta_time(MetaKey::LastBackupAt, now)?;
    log.info(&format!("backed up to {}", copy.display()));
    Ok(())
}

fn check_once_a_week(database: &Database, log: &Log) -> Result<(), HelperError> {
    let last = database.meta_time(MetaKey::LastCheckAt)?;
    let due = last.is_none_or(|time| clock::now_milliseconds() - time >= CHECK_EVERY_MILLISECONDS);
    if !due {
        return Ok(());
    }
    check_database(database)?;
    log.info("the weekly check of the database passed");
    Ok(())
}

fn check_database(database: &Database) -> Result<(), HelperError> {
    database.check()?;
    database.set_meta_time(MetaKey::LastCheckAt, clock::now_milliseconds())?;
    Ok(())
}
