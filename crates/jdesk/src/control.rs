//! The local socket that a `jdesk` command uses to ask the running helper for something.
//!
//! One request and one reply, each a line of JSON. The socket is a file in the data folder,
//! which only its owner can open.

use std::io::{BufRead, BufReader, Write};
use std::os::unix::net::UnixStream;
use std::path::Path;
use std::time::Duration;

use jdesk_core::record::Patch;
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};

use crate::error::HelperError;

pub const SOCKET_NAME: &str = "helper.sock";

#[derive(Debug, Serialize, Deserialize)]
pub enum Request {
    /// Answered with a `Status`.
    Status,
    /// Answered with the text of a report.
    Report,
    /// Answered with a one-time start address.
    Open,
    /// Makes the rows of the chat with this ID again from its trace. Answered with nothing.
    Rebuild(String),
    /// Has the backups go to this folder, which the installer has made. Answered with nothing.
    SetBackupFolder(String),
    /// Writes made-up rows and is answered with the change number. Only a test instance accepts it.
    Write(Vec<Patch>),
}

#[derive(Debug, Serialize, Deserialize)]
pub enum Reply<Answer> {
    Done(Answer),
    Failed(String),
}

/// Asks the helper that runs on `data_folder` for one thing. Fails when no helper is running there.
pub fn ask<Answer: DeserializeOwned>(
    data_folder: &Path,
    request: &Request,
) -> Result<Answer, HelperError> {
    ask_on(connect(data_folder)?, data_folder, request)
}

/// The same, and fails when the answer takes longer than `limit`.
pub fn ask_within<Answer: DeserializeOwned>(
    data_folder: &Path,
    request: &Request,
    limit: Duration,
) -> Result<Answer, HelperError> {
    let stream = connect(data_folder)?;
    stream
        .set_read_timeout(Some(limit))
        .map_err(HelperError::Runtime)?;
    ask_on(stream, data_folder, request)
}

fn connect(data_folder: &Path) -> Result<UnixStream, HelperError> {
    UnixStream::connect(data_folder.join(SOCKET_NAME))
        .map_err(|_| HelperError::NotRunning(data_folder.to_path_buf()))
}

fn ask_on<Answer: DeserializeOwned>(
    mut stream: UnixStream,
    data_folder: &Path,
    request: &Request,
) -> Result<Answer, HelperError> {
    let socket = data_folder.join(SOCKET_NAME);

    let mut line = serde_json::to_string(request).map_err(HelperError::Protocol)?;
    line.push('\n');
    stream
        .write_all(line.as_bytes())
        .map_err(HelperError::io("write to", &socket))?;

    let mut reply = String::new();
    BufReader::new(stream)
        .read_line(&mut reply)
        .map_err(HelperError::io("read from", &socket))?;
    match serde_json::from_str(&reply).map_err(HelperError::Protocol)? {
        Reply::Done(answer) => Ok(answer),
        Reply::Failed(reason) => Err(HelperError::Refused(reason)),
    }
}
