//! `jdesk serve`: the helper's start-up and its clean stop.

use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

use jdesk_store::{ContentStore, DataFolder, Database, MetaKey, RecordWriter, StopSign};
use tokio::net::UnixListener;
use tokio::signal::unix::{SignalKind, signal};
use tokio::sync::Mutex;
use tokio::task::JoinError;

use crate::api::{self, Api, SettingsPlace, SignIn};
use crate::artefact_server::{self, ArtefactPages};
use crate::artefacts::ArtefactWatch;
use crate::backups::Backups;
use crate::chats::{Agents, Chats, OutsideFolders, Settings};
use crate::clock;
use crate::config::{Config, Instance};
use crate::control;
use crate::control_server::ControlServer;
use crate::crash;
use crate::environment::{self, Source};
use crate::error::HelperError;
use crate::hold;
use crate::install::Places;
use crate::limits::FixedLimits;
use crate::lock::InstanceLock;
use crate::log::Log;
use crate::random;
use crate::readers::Readers;
use crate::scope::Scopes;
use crate::servers::Servers;
use crate::status::Program;
use crate::upkeep::{Jobs, Upkeep, check_database};
use crate::windows::{Links, PowerShell, Windows};
use crate::writer::Writer;

const LOG_LIMIT_BYTES: u64 = 5 * 1024 * 1024;
const SHELL_LIMIT: Duration = Duration::from_secs(20);
/// The programs the agents need. A missing one is reported, and the helper still starts.
const PROGRAMS: [&str; 2] = ["node", "agy"];
const UPKEEP_EVERY: Duration = Duration::from_secs(60 * 60);
/// The user can ask for a backup while the jobs run, so it is looked for until they are done.
const LOOK_FOR_ASKED_BACKUP_EVERY: Duration = Duration::from_secs(1);

/// Runs the helper until it is told to stop with SIGTERM or SIGINT, or until a part of it fails.
/// Either way it ends every agent first.
pub async fn serve(config: Config) -> Result<(), HelperError> {
    // Listened for from the first moment, so a stop during start-up is also a clean one.
    let mut terminate = signal(SignalKind::terminate()).map_err(HelperError::Runtime)?;
    let mut interrupt = signal(SignalKind::interrupt()).map_err(HelperError::Runtime)?;

    let folder = DataFolder::open(&config.data)?;
    let log = Arc::new(Log::open(&folder.logs(), LOG_LIMIT_BYTES)?);
    crash::record_panics_in(folder.crashes());
    let _lock = InstanceLock::take(&folder.root().join("helper.lock"))?;

    let mut database = Database::open(&folder)?;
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

    let agents = Agents {
        adapters: config.adapters,
        fake: config.fake_agent,
    };
    let adapters = agents.installed_adapters();
    for adapter in &adapters {
        match &adapter.version {
            Some(version) => log.info(&format!("found {} {version}", adapter.package)),
            None => log.warn(&format!("{} is not installed", adapter.package)),
        }
    }

    let sign_in = SignIn::open(&folder.root().join("sessions.json"), &log);
    let socket = folder.root().join(control::SOCKET_NAME);
    // A socket file left by a run that was killed. The lock above proves no other helper is using it.
    if socket.exists() {
        std::fs::remove_file(&socket).map_err(HelperError::io("delete", &socket))?;
    }
    let control_listener =
        UnixListener::bind(&socket).map_err(HelperError::io("listen on", &socket))?;
    let api_listener = api::listen(config.port).await?;
    let port = api_listener
        .local_addr()
        .map_err(HelperError::Runtime)?
        .port();
    let artefact_listener = api::listen(config.artefact_port).await?;
    let artefact_port = artefact_listener
        .local_addr()
        .map_err(HelperError::Runtime)?
        .port();
    let pages = Arc::new(ArtefactPages::new(artefact_port, port));
    warn_without_interface(config.interface.as_deref(), &log);

    let now = clock::now_milliseconds();
    database.set_meta_time(MetaKey::RunningSince, now)?;
    let contents = Arc::new(ContentStore::new(&folder));
    let mut record = RecordWriter::new(contents.clone());
    record.cut_short_all(&mut database, now)?;
    if let Err(error) = database.delete_files_left(&folder) {
        log.warn(&format!("files of a deleted chat are left: {error}"));
    }
    let (writer, mut writer_thread) =
        Writer::start(database, record, contents.clone(), log.clone());
    let readers = Arc::new(Readers::new(folder.clone()));
    let backups = Arc::new(Backups::new(
        folder.clone(),
        config.backup,
        readers.clone(),
        writer.clone(),
    ));
    let mut upkeep = Upkeep::new(Jobs {
        folder: folder.clone(),
        backups: backups.clone(),
        contents: contents.clone(),
        log: log.clone(),
        stop: StopSign::default(),
    });
    let runtime_folder = std::env::var("XDG_RUNTIME_DIR").unwrap_or_default();
    let servers = Arc::new(Servers::new(
        &folder,
        login_environment.home(),
        writer.clone(),
        log.clone(),
    ));
    let limits = FixedLimits {
        idle: config.idle,
        live_limit: config.live_limit,
    };
    let chosen = readers.read(|reader| reader.settings()).await?;
    let session_file = hold::session_file(Path::new(&runtime_folder));
    let power_shell = PowerShell::new(
        config.instance,
        config.fake_power_shell,
        login_environment.clone(),
        session_file.clone(),
    );
    let (windows, news) = Windows::new(
        readers.clone(),
        log.clone(),
        power_shell,
        Links::new(config.instance, api::address(port)),
        config.instance,
        chosen.clone(),
    );
    let windows = Arc::new(windows);
    let chats = Arc::new(Chats::new(Settings {
        readers: readers.clone(),
        writer: writer.clone(),
        log: log.clone(),
        data: folder.clone(),
        contents: contents.clone(),
        environment: login_environment,
        session_file,
        agents,
        scopes: Scopes::new(config.instance, &config.data),
        servers: servers.clone(),
        own_server: api::own_server_address(port),
        live_limit: limits.live_limit(&chosen),
        idle: limits.idle(&chosen),
        stall: config.stall,
        outside: OutsideFolders {
            hidden: config.hidden_folder.clone(),
            only: config.outside_folder,
        },
        windows: windows.clone(),
    }));
    chats.read_older_chats(chosen.reads_older_chats());
    chats.end_agents_left_running().await;
    if let Err(error) = chats.refresh_stored_offers().await {
        log.warn(&format!("could not go over the stored commands: {error}"));
    }
    let artefacts = ArtefactWatch::start(&folder, &readers, writer.clone(), log.clone()).await?;
    let api = Arc::new(Api {
        port,
        run_id: random::token()?,
        readers,
        writer: writer.clone(),
        contents: contents.clone(),
        hidden_folder: config.hidden_folder,
        chats: chats.clone(),
        servers,
        settings: SettingsPlace {
            limits,
            backups: backups.clone(),
            installed: installed_places(config.instance),
            changing: Mutex::default(),
        },
        windows: windows.clone(),
        sign_in,
        pages: pages.clone(),
        interface: config.interface,
        log: log.clone(),
    });
    let control = Arc::new(ControlServer {
        api: api.clone(),
        instance: config.instance,
        folder: folder.clone(),
        backups: backups.clone(),
        programs,
        adapters,
    });
    let control_task = tokio::spawn(control.serve(control_listener));
    let mut api_task = tokio::spawn(api::serve(api_listener, api));
    let mut pages_task = tokio::spawn(artefact_server::serve(
        artefact_listener,
        pages,
        contents,
        log.clone(),
    ));
    let artefacts_task = tokio::spawn(artefacts.run());
    let time_task = tokio::spawn(chats.clone().keep_time());
    let alerts_task = tokio::spawn(windows.clone().show_alerts(news));
    let working = chats.clone();
    let awake_task = tokio::spawn(windows.keep_awake(move || working.is_working()));
    log.info(&format!(
        "ready: version {}, address {}, artefacts on port {artefact_port}, data in {}",
        env!("JDESK_VERSION"),
        api::address(port),
        folder.root().display()
    ));

    let mut upkeep_timer = tokio::time::interval(UPKEEP_EVERY);
    let mut asked_timer = tokio::time::interval(LOOK_FOR_ASKED_BACKUP_EVERY);
    let mut is_writer_there = true;
    let ended = loop {
        tokio::select! {
            _ = terminate.recv() => break Ok(()),
            _ = interrupt.recv() => break Ok(()),
            _ = upkeep_timer.tick() => upkeep.start_due_jobs(),
            _ = asked_timer.tick() => if backups.is_asked() {
                upkeep.start_due_jobs();
            },
            // None of these ends by itself. Without one of them the helper is no use, so it stops and systemd starts it again.
            _ = &mut writer_thread => {
                is_writer_there = false;
                break Err(HelperError::WriterStopped);
            }
            ended = &mut api_task => break Err(port_error(ended)),
            ended = &mut pages_task => break Err(port_error(ended)),
        }
    };
    if let Err(error) = &ended {
        log.error(&format!("stopping after a failure: {error}"));
    }

    api_task.abort();
    pages_task.abort();
    control_task.abort();
    time_task.abort();
    artefacts_task.abort();
    // Before the agents end, because the user stopped them and needs no alert of it.
    alerts_task.abort();
    awake_task.abort();
    chats.stop().await;
    upkeep.stop().await;
    if is_writer_there {
        writer.stop()?;
        let database = writer_thread.await.map_err(HelperError::Task)?;
        database.clear_meta(MetaKey::RunningSince)?;
    }
    // Best effort: a socket file left behind is removed at the next start.
    let _ = std::fs::remove_file(&socket);
    log.info("stopped");
    ended
}

fn installed_places(instance: Instance) -> Option<Places> {
    if instance != Instance::Daily {
        return None;
    }
    let places = Places::read(|name| std::env::var(name).ok()).ok()?;
    places.record.is_file().then_some(places)
}

fn port_error(ended: Result<(), JoinError>) -> HelperError {
    match ended {
        Ok(()) => HelperError::PortClosed,
        Err(error) => HelperError::Task(error),
    }
}

fn warn_without_interface(interface: Option<&Path>, log: &Log) {
    match interface {
        None => log.warn("JDESK_INTERFACE is not set, so no interface is served"),
        Some(folder) if !folder.join(api::PAGE).exists() => {
            log.warn(&format!(
                "there is no built interface in {}",
                folder.display()
            ));
        }
        Some(_) => {}
    }
}
