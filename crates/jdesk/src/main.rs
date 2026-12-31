//! The jdesk helper and its command line.

mod clock;
mod config;
mod crash;
mod environment;
mod error;
mod lock;
mod log;
mod serve;

use std::process::ExitCode;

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
}

fn main() -> ExitCode {
    let cli = Cli::parse();
    let result = match cli.command {
        Command::Serve => serve(),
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
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(HelperError::Runtime)?;
    runtime.block_on(serve::serve(config))
}
