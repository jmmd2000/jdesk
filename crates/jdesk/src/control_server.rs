//! The helper's side of the local socket.

use std::collections::HashMap;
use std::sync::Arc;

use jdesk_store::DataFolder;
use serde::Serialize;
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::net::{UnixListener, UnixStream};

use crate::api::{self, Api};
use crate::backups::Backups;
use crate::chats::InstalledAdapter;
use crate::clock;
use crate::config::Instance;
use crate::control::{Reply, Request};
use crate::error::HelperError;
use crate::scope;
use crate::status::{Found, Program, Status};

/// What the answers are made from.
pub struct ControlServer {
    pub api: Arc<Api>,
    pub instance: Instance,
    pub folder: DataFolder,
    pub backups: Arc<Backups>,
    pub programs: Vec<Program>,
    pub adapters: Vec<InstalledAdapter>,
}

impl ControlServer {
    /// Answers each connection on a task of its own, so a caller that says nothing holds up nobody.
    pub async fn serve(self: Arc<Self>, listener: UnixListener) {
        loop {
            let stream = match listener.accept().await {
                Ok((stream, _)) => stream,
                Err(error) => {
                    api::pause_after_failed_accept(&self.api.log, &error).await;
                    continue;
                }
            };
            let server = self.clone();
            tokio::spawn(async move {
                if let Err(error) = server.answer(stream).await {
                    let log = &server.api.log;
                    log.warn(&format!("a request on the local socket failed: {error}"));
                }
            });
        }
    }

    async fn answer(&self, mut stream: UnixStream) -> Result<(), HelperError> {
        let caller = stream.peer_cred().map_err(HelperError::Runtime)?.pid();
        let mut line = String::new();
        BufReader::new(&mut stream)
            .read_line(&mut line)
            .await
            .map_err(HelperError::Runtime)?;

        let reply = match serde_json::from_str(&line) {
            Ok(Request::Status) => reply_line(self.status().await),
            Ok(Request::Open) => reply_line(self.start_address(caller)),
            Ok(Request::Rebuild(chat_id)) => {
                let rebuilt = self.api.chats.rebuild(&chat_id).await;
                reply_line(rebuilt.map_err(|error| refused(&error.to_string())))
            }
            Ok(Request::SetBackupFolder(folder)) => {
                let chosen = self.backups.choose(Some(folder), HashMap::new(), true);
                let chosen = chosen.await.map(|_| ());
                reply_line(chosen.map_err(|error| refused(&error.to_string())))
            }
            Ok(Request::Write(patches)) if self.instance == Instance::Test => {
                reply_line(self.api.writer.write(patches).await)
            }
            Ok(Request::Write(_)) => {
                reply_line::<i64>(Err(refused("only a test instance takes rows")))
            }
            Err(error) => reply_line::<String>(Err(refused(&format!(
                "the request was not understood: {error}"
            )))),
        }?;
        stream
            .write_all(reply.as_bytes())
            .await
            .map_err(HelperError::Runtime)
    }

    async fn status(&self) -> Result<Status, HelperError> {
        let address = api::address(self.api.port);
        let folder = self.folder.clone();
        let backups = self.backups.clone();
        let programs = self.programs.clone();
        let adapters = self.adapters.clone();
        let awake = self.api.chats.awake();
        let alerts_problem = self.api.windows.alerts_problem();
        self.api
            .readers
            .read(move |reader| {
                let found = Found {
                    programs,
                    adapters,
                    alerts_problem,
                };
                Status::gather(reader, address, &folder, &backups, found, awake)
            })
            .await
    }

    /// Refuses a caller inside a chat's scope. That stops an agent that asks by mistake.
    fn start_address(&self, caller: Option<i32>) -> Result<String, HelperError> {
        if caller.is_none_or(scope::holds_process) {
            return Err(refused("a chat's agent can't open jdesk"));
        }
        let token = self
            .api
            .sign_in
            .new_start_token(clock::now_milliseconds())?;
        Ok(format!(
            "{}/start?token={token}",
            api::address(self.api.port)
        ))
    }
}

fn refused(reason: &str) -> HelperError {
    HelperError::Refused(reason.to_string())
}

fn reply_line<Answer: Serialize>(
    answer: Result<Answer, HelperError>,
) -> Result<String, HelperError> {
    let reply = match answer {
        Ok(answer) => Reply::Done(answer),
        Err(HelperError::Refused(reason)) => Reply::Failed(reason),
        Err(error) => Reply::Failed(error.to_string()),
    };
    let mut line = serde_json::to_string(&reply).map_err(HelperError::Protocol)?;
    line.push('\n');
    Ok(line)
}
