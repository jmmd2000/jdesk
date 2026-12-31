//! `jdesk serve`: the helper's start-up, its upkeep and its clean stop.

use std::path::Path;
use std::time::Duration;

use jdesk_store::{DataFolder, Database, MetaKey, Reader, run_daily_backup};
use time::OffsetDateTime;
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::net::{UnixListener, UnixStream};
use tokio::signal::unix::{SignalKind, signal};

use crate::clock;
use crate::config::Config;
use crate::control::{self, Reply, Request};
use crate::crash;
use crate::environment::{self, Source};
use crate::error::HelperError;
use crate::lock::InstanceLock;
use crate::log::Log;
use crate::status::{Program, Status};

const LOG_LIMIT_BYTES: u64 = 5 * 1024 * 1024;
const SHELL_LIMIT: Duration = Duration::from_secs(20);
/// The programs the agents need. A missing one is reported, and the helper still starts.
const PROGRAMS: [&str; 2] = ["node", "agy"];
const UPKEEP_EVERY: Duration = Duration::from_secs(60 * 60);
const DAY_MILLISECONDS: i64 = 24 * 60 * 60 * 1000;
const CHECK_EVERY_MILLISECONDS: i64 = 7 * DAY_MILLISECONDS;

/// Runs the helper until it is told to stop with SIGTERM or SIGINT.
pub async fn serve(config: Config) -> Result<(), HelperError> {
    // Listened for from the first moment, so a stop during start-up is also a clean one.
    let mut terminate = signal(SignalKind::terminate()).map_err(HelperError::Runtime)?;
    let mut interrupt = signal(SignalKind::interrupt()).map_err(HelperError::Runtime)?;

    let folder = DataFolder::open(&config.data)?;
    let log = Log::open(&folder.logs(), LOG_LIMIT_BYTES)?;
    crash::record_panics_in(folder.crashes());
    let _lock = InstanceLock::take(&folder.root().join("helper.lock"))?;

    let database = Database::open(&folder)?;
    let reader = Reader::open(&folder)?;
    if database.meta_time(MetaKey::RunningSince)?.is_some() {
        log.warn("the last run did not stop cleanly, so the database is being checked");
        check_database(&database)?;
    }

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
    let mut programs = Vec::new();
    for name in PROGRAMS {
        let path = login_environment.find_program(name);
        match &path {
            Some(path) => log.info(&format!("found {name} at {}", path.display())),
            None => log.warn(&format!("{name} is not on the login shell's PATH")),
        }
        programs.push(Program {
            name: name.to_string(),
            path: path.map(|path| path.display().to_string()),
        });
    }

    let backup_folder = config
        .backup
        .clone()
        .unwrap_or_else(|| folder.backups().join("daily"));
    let socket = folder.root().join(control::SOCKET_NAME);
    // A socket file left by a run that was killed. The lock above proves no other helper is using it.
    if socket.exists() {
        std::fs::remove_file(&socket).map_err(HelperError::io("delete", &socket))?;
    }
    let listener = UnixListener::bind(&socket).map_err(HelperError::io("listen on", &socket))?;

    database.set_meta_time(MetaKey::RunningSince, clock::now_milliseconds())?;
    log.info(&format!(
        "ready: version {}, data in {}",
        env!("CARGO_PKG_VERSION"),
        folder.root().display()
    ));

    let mut upkeep = tokio::time::interval(UPKEEP_EVERY);
    loop {
        tokio::select! {
            _ = terminate.recv() => break,
            _ = interrupt.recv() => break,
            _ = upkeep.tick() => run_upkeep(&database, &folder, &backup_folder, &log),
            connection = listener.accept() => {
                if let Ok((stream, _)) = connection {
                    let reply = match Status::gather(&reader, &folder, &backup_folder, programs.clone()) {
                        Ok(status) => Reply::Status(Box::new(status)),
                        Err(error) => Reply::Failed(error.to_string()),
                    };
                    if let Err(error) = answer(stream, reply).await {
                        log.warn(&format!("a status request failed: {error}"));
                    }
                }
            }
        }
    }

    database.clear_meta(MetaKey::RunningSince)?;
    // Best effort: a socket file left behind is removed at the next start.
    let _ = std::fs::remove_file(&socket);
    log.info("stopped");
    Ok(())
}

/// The jobs that run in the background: a backup once a day and a full check once a week.
/// A failure is logged and tried again at the next upkeep. It never stops the helper.
fn run_upkeep(database: &Database, folder: &DataFolder, backup_folder: &Path, log: &Log) {
    if let Err(error) = back_up_once_a_day(database, folder, backup_folder, log) {
        log.error(&format!("the daily backup failed: {error}"));
        record_failure(database, MetaKey::LastBackupFailedAt, log);
    }
    if let Err(error) = check_once_a_week(database, log) {
        log.error(&format!("the weekly check failed: {error}"));
        record_failure(database, MetaKey::LastCheckFailedAt, log);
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
    database.clear_meta(MetaKey::LastBackupFailedAt)?;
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
    database.clear_meta(MetaKey::LastCheckFailedAt)?;
    Ok(())
}

/// Stores the time of a failure for `jdesk status` to show.
fn record_failure(database: &Database, key: MetaKey, log: &Log) {
    if let Err(error) = database.set_meta_time(key, clock::now_milliseconds()) {
        log.error(&format!("could not record the failure: {error}"));
    }
}

/// Reads one request line from a `jdesk` command and writes the reply.
async fn answer(stream: UnixStream, reply: Reply) -> Result<(), HelperError> {
    let (reader, mut writer) = stream.into_split();
    let mut line = String::new();
    BufReader::new(reader)
        .read_line(&mut line)
        .await
        .map_err(HelperError::Runtime)?;
    let reply = match serde_json::from_str::<Request>(&line) {
        Ok(Request::Status) => reply,
        Err(error) => Reply::Failed(format!("the request was not understood: {error}")),
    };

    let mut text = serde_json::to_string(&reply).map_err(HelperError::Protocol)?;
    text.push('\n');
    writer
        .write_all(text.as_bytes())
        .await
        .map_err(HelperError::Runtime)
}
