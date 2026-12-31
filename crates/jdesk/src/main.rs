//! The jdesk helper and its command line.

mod backup_access;
mod clock;
mod command;
mod config;
mod control;
mod crash;
mod environment;
mod environment_file;
mod error;
mod hold;
mod install;
mod lock;
mod log;
mod serve;
mod status;

use std::path::Path;
use std::process::ExitCode;
use std::time::Duration;

use clap::{Parser, Subcommand};

use crate::config::Config;
use crate::error::HelperError;

#[derive(Parser)]
#[command(
    name = "jdesk",
    version,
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
    /// Prints the running helper's sizes, free space, last backup and last check
    Status,
    /// Starts the helper and keeps this WSL session open. The Windows start task runs it
    Hold,
    /// Installs this program as the daily copy. Use `make install`
    Install {
        /// A folder on a Windows drive for the daily backup, such as 'D:\jdesk backup'
        #[arg(long)]
        backup: Option<String>,
        /// How many seconds the helper may take to answer
        #[arg(long, default_value_t = 60)]
        wait: u64,
    },
    /// Reverses what the installer changed, and keeps the data. Use `make uninstall`
    Uninstall,
}

fn main() -> ExitCode {
    let cli = Cli::parse();
    let result = match cli.command {
        Command::Serve => serve(),
        Command::Status => status(),
        Command::Hold => hold::hold(),
        Command::Install { backup, wait } => {
            install::install(backup.as_deref(), Duration::from_secs(wait))
        }
        Command::Uninstall => install::uninstall(),
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("jdesk: {error}");
            ExitCode::FAILURE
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

fn status() -> Result<(), HelperError> {
    let config = Config::read(|name| std::env::var(name).ok())?;
    match control::ask(&config.data, &control::Request::Status)? {
        control::Reply::Status(status) => {
            let access_warning = if status.backup_is_elsewhere {
                runtime()?.block_on(backup_access::warning(Path::new(&status.backup_folder)))
            } else {
                None
            };
            println!(
                "{}",
                status.report(clock::now_milliseconds(), access_warning)
            );
            Ok(())
        }
        control::Reply::Failed(reason) => Err(HelperError::Refused(reason)),
    }
}
