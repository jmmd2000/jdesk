//! The jdesk helper and its command line.

mod acp;
mod api;
mod artefact_server;
mod artefacts;
mod backup_access;
mod backup_folder;
mod backups;
mod chats;
mod clock;
mod command;
mod config;
mod control;
mod control_server;
mod crash;
mod environment;
mod environment_file;
mod error;
mod folder_files;
mod git;
mod hold;
mod install;
mod limits;
mod lock;
mod log;
mod log_words;
mod login_shell;
mod private_file;
mod projects;
mod random;
mod readers;
mod report;
mod scope;
mod serve;
mod servers;
mod setup;
mod skills;
mod slow;
mod status;
#[cfg(test)]
mod test_program;
mod trust;
mod upkeep;
mod windows;
mod writer;

use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::{Duration, Instant};

use clap::{Parser, Subcommand, ValueEnum};

use crate::config::{Config, Instance};
use crate::error::HelperError;
use crate::install::Places;
use crate::status::Status;

/// Windows is asked too, which can take half a minute.
const REPORT_LIMIT: Duration = Duration::from_secs(45);
/// The window knows by it that an update was refused because of a chat. The `install` of a release has the other codes.
const CHATS_WORKING: u8 = 16;
const LOOK_EVERY: Duration = Duration::from_millis(200);

#[derive(Parser)]
#[command(
    name = "jdesk",
    version = env!("JDESK_VERSION"),
    about = "One desktop app for Claude Code, Codex and Antigravity"
)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Runs the helper until it is stopped
    Serve,
    /// Prints a start address that signs a browser in. It works once, within five minutes. The installed copy starts when
    /// it doesn't run
    Open {
        /// How many seconds a helper that had to be started may take to answer
        #[arg(long, default_value_t = 60)]
        wait: u64,
    },
    /// Prints the running helper's sizes, free space, last backup and last check
    Status,
    /// Prints the versions, the settings, the logs and the state of the helper, for someone who looks into a problem. It
    /// names no chat and no folder, and works with no helper too
    Report,
    /// Makes a chat's rows again from its trace. It needs a running helper, and copies the database first
    Rebuild {
        /// The chat's ID
        chat: String,
    },
    /// Starts the helper and keeps this WSL session open. The Windows start task runs it
    Hold,
    /// Installs this program as the daily copy. `make install` and the `install` of a release run it
    Install {
        /// A folder on another physical disk for the daily backup, as a Windows path such as 'X:\jdesk backup'
        #[arg(long)]
        backup: Option<String>,
        /// The folder of the built interface
        #[arg(long)]
        interface: PathBuf,
        /// The folder of the adapters, whose `node_modules` has no links that lead out of it
        #[arg(long)]
        adapters: PathBuf,
        /// How many seconds the helper may take to answer
        #[arg(long, default_value_t = 60)]
        wait: u64,
    },
    /// Fails when an install can't go on now. The `install` of a release asks before it fetches anything
    #[command(hide = true)]
    MayInstall,
    /// Prints the PATH of the login shell. The `install` of a release looks for Node with it
    #[command(hide = true)]
    LoginPath,
    /// Keeps the installed copy running with no window and no terminal open, from the Windows sign-in on, or stops that
    Background { state: Turn },
    /// Reverses what the installer changed, and keeps the data
    Uninstall,
}

#[derive(Clone, Copy, ValueEnum)]
enum Turn {
    On,
    Off,
}

fn main() -> ExitCode {
    let cli = Cli::parse();
    let result = match cli.command {
        Command::Serve => serve(),
        Command::Open { wait } => open(Duration::from_secs(wait)),
        Command::Status => status(),
        Command::Report => report(),
        Command::Rebuild { chat } => rebuild(chat),
        Command::Hold => hold::hold(),
        Command::Install {
            backup,
            interface,
            adapters,
            wait,
        } => {
            let built = install::Built {
                interface,
                adapters,
            };
            install::install(backup.as_deref(), &built, Duration::from_secs(wait))
        }
        Command::MayInstall => install::may_install(),
        Command::LoginPath => login_path(),
        Command::Background { state } => background(state),
        Command::Uninstall => install::uninstall(),
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("jdesk: {error}");
            match error {
                HelperError::ChatsWorking(_) => ExitCode::from(CHATS_WORKING),
                _ => ExitCode::FAILURE,
            }
        }
    }
}

fn serve() -> Result<(), HelperError> {
    let config = Config::read(|name| std::env::var(name).ok())?;
    runtime()?.block_on(serve::serve(config))
}

fn runtime() -> Result<tokio::runtime::Runtime, HelperError> {
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(HelperError::Runtime)
}

fn login_path() -> Result<(), HelperError> {
    let shell = std::env::var_os("SHELL").map_or_else(|| PathBuf::from("/bin/sh"), PathBuf::from);
    let path = runtime()?.block_on(environment::login_path(&shell, login_shell::SHELL_LIMIT));
    println!("{}", path.ok_or(HelperError::NoLoginShell)?);
    Ok(())
}

fn open(wait: Duration) -> Result<(), HelperError> {
    let config = Config::read(|name| std::env::var(name).ok())?;
    let ask = || control::ask::<String>(&config.data, &control::Request::Open);
    let mut answer = ask();
    // Only the installed copy is a service.
    if config.instance == Instance::Daily && matches!(answer, Err(HelperError::NotRunning(_))) {
        hold::start_helper()?;
        let deadline = Instant::now() + wait;
        answer = ask();
        while matches!(answer, Err(HelperError::NotRunning(_))) && Instant::now() < deadline {
            std::thread::sleep(LOOK_EVERY);
            answer = ask();
        }
    }
    println!("{}", answer?);
    Ok(())
}

fn background(state: Turn) -> Result<(), HelperError> {
    let places = Places::read(|name| std::env::var(name).ok())?;
    let is_on = matches!(state, Turn::On);
    let now = install::background::read_or_turn(&places, None, Some(is_on))?;
    install::report(&now);
    Ok(())
}

fn rebuild(chat: String) -> Result<(), HelperError> {
    let config = Config::read(|name| std::env::var(name).ok())?;
    control::ask::<()>(&config.data, &control::Request::Rebuild(chat))?;
    println!("Rebuilt the chat from its trace");
    Ok(())
}

fn report() -> Result<(), HelperError> {
    let config = Config::read(|name| std::env::var(name).ok())?;
    let answer = control::ask_within(&config.data, &control::Request::Report, REPORT_LIMIT);
    let text = match answer {
        Ok(text) => text,
        Err(HelperError::NotRunning(_)) => {
            let reason = "The helper doesn't run".to_string();
            runtime()?.block_on(report::without_helper(config, reason))
        }
        Err(_) => {
            let reason = "The helper runs and gave no answer".to_string();
            runtime()?.block_on(report::without_helper(config, reason))
        }
    };
    print!("{text}");
    Ok(())
}

fn status() -> Result<(), HelperError> {
    let config = Config::read(|name| std::env::var(name).ok())?;
    let status: Status = control::ask(&config.data, &control::Request::Status)?;
    let access_warning = if status.backup_is_elsewhere && status.backup_is_there {
        let folder = Path::new(&status.backup_folder);
        let own = std::env::vars().collect();
        let access = runtime()?.block_on(backup_access::read(folder, &own));
        access.warning(folder)
    } else {
        None
    };
    let about = match status.data_free_bytes {
        Some(_) => None,
        None => runtime()?.block_on(report::ask_windows(&config)).ok(),
    };
    let status = status.with_free_space(about.and_then(|about| about.disk_free_bytes));
    println!(
        "{}",
        status.report(clock::now_milliseconds(), access_warning)
    );
    Ok(())
}
