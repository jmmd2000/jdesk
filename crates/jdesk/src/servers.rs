//! The user's list of MCP servers: the file that keeps it, and what each agent gets of it.
//!
//! The file holds tokens. They leave it only for an agent, in the request that opens a session.

use std::fs;
use std::io::{ErrorKind, Read};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use jdesk_core::agent::Agent;
use jdesk_core::api::HelperEvent;
use jdesk_core::mcp_server::{McpServer, ServerError, StoredServer, lacking};
use jdesk_core::mcp_use::{ServerOrigin, StartedServer};
use jdesk_core::own_server::OwnServer;
use jdesk_core::secrets::KnownSecrets;
use jdesk_store::DataFolder;
use serde_json::Value;
use tokio::sync::Mutex;

use crate::error::HelperError;
use crate::log::Log;
use crate::private_file;
use crate::trust::places;
use crate::writer::Writer;

/// The file in the data folder.
const FILE_NAME: &str = "servers.json";
/// A larger config of an agent is not read. Claude keeps more in its own than its servers, so it can be a few MB.
const LARGEST_CONFIG: u64 = 64 * 1024 * 1024;

pub struct Servers {
    file: PathBuf,
    /// The user's home folder.
    home: Option<PathBuf>,
    /// Held while the file is read and written again.
    changing: Mutex<()>,
    writer: Writer,
    log: Arc<Log>,
}

/// What a chat's agent gets.
#[derive(Default)]
pub struct HandedServers {
    /// The servers that the agent lacks, as ACP names them.
    pub servers: Vec<Value>,
    /// Every server that the agent starts with, its own ones first.
    pub started: Vec<StartedServer>,
    /// The secrets of the whole list. An agent can come upon one that it was not given.
    pub secrets: KnownSecrets,
    /// False when a config of the agent can't be understood, so that `started` may lack a server.
    pub is_every_config_read: bool,
}

#[derive(Debug, thiserror::Error)]
pub enum SaveError {
    #[error(transparent)]
    Refused(#[from] ServerError),
    #[error(transparent)]
    Helper(#[from] HelperError),
}

impl Servers {
    pub fn new(data: &DataFolder, home: Option<PathBuf>, writer: Writer, log: Arc<Log>) -> Servers {
        Servers {
            file: data.root().join(FILE_NAME),
            home,
            changing: Mutex::new(()),
            writer,
            log,
        }
    }

    pub async fn list(&self) -> Result<Vec<StoredServer>, HelperError> {
        let file = self.file.clone();
        tokio::task::spawn_blocking(move || read_list(&file))
            .await
            .map_err(HelperError::Task)?
    }

    /// Adds a server, or replaces the one with its ID.
    pub async fn save(&self, server: McpServer) -> Result<(), SaveError> {
        let _changing = self.changing.lock().await;
        let mut list = self.list().await?;
        let server = StoredServer::new(server, &list)?;
        match list.iter_mut().find(|other| other.id() == server.id()) {
            Some(earlier) => *earlier = server,
            None => list.push(server),
        }
        Ok(self.write(list).await?)
    }

    pub async fn remove(&self, id: String) -> Result<(), HelperError> {
        let _changing = self.changing.lock().await;
        let mut list = self.list().await?;
        list.retain(|server| server.id() != id);
        self.write(list).await
    }

    async fn write(&self, list: Vec<StoredServer>) -> Result<(), HelperError> {
        let file = self.file.clone();
        let written = tokio::task::spawn_blocking(move || {
            let text = serde_json::to_string_pretty(&list).map_err(HelperError::Protocol)?;
            private_file::write(&file, &text)
        });
        written.await.map_err(HelperError::Task)??;
        self.writer.tell(HelperEvent::SettingsChanged);
        Ok(())
    }

    /// The names of the servers in the agent's own config, without those of a folder.
    pub async fn own_names(&self, agent: &Arc<dyn Agent>) -> Result<Vec<String>, HelperError> {
        let own = self.own_servers(agent, Vec::new()).await?;
        Ok(own.servers.into_iter().map(|server| server.name).collect())
    }

    async fn own_servers(
        &self,
        agent: &Arc<dyn Agent>,
        places: Vec<PathBuf>,
    ) -> Result<OwnServers, HelperError> {
        let agent = Arc::clone(agent);
        let home = self.home.clone();
        let read = move || read_own_servers(agent.as_ref(), &places, home.as_deref());
        tokio::task::spawn_blocking(read)
            .await
            .map_err(HelperError::Task)
    }

    /// What an agent gets in this folder. A list that can't be read is the same as an empty one, so that the chat still
    /// starts.
    pub async fn hand_to(
        &self,
        agent: &Arc<dyn Agent>,
        folder: &Path,
    ) -> Result<HandedServers, HelperError> {
        let list = match self.list().await {
            Ok(list) => list,
            Err(error) => {
                self.log
                    .error(&format!("a chat starts with no MCP servers: {error}"));
                Vec::new()
            }
        };
        let own = self.own_servers(agent, folders_of(folder)).await?;
        let is_every_config_read = own.unreadable.is_empty();
        for file in own.unreadable {
            let file = file.display();
            self.log
                .warn(&format!("could not read the MCP servers in {file}"));
        }
        let lacking = lacking(&list, &own.servers);
        let named = |name: &str, origin| StartedServer {
            name: name.to_string(),
            origin,
        };
        let mut started: Vec<StartedServer> = Vec::new();
        for server in own.servers.iter().filter(|server| server.is_on) {
            // One file can name a server of another.
            if !started.iter().any(|one| one.name == server.name) {
                started.push(named(&server.name, ServerOrigin::Agent));
            }
        }
        started.extend(
            lacking
                .iter()
                .map(|server| named(server.name(), ServerOrigin::Jdesk)),
        );
        Ok(HandedServers {
            is_every_config_read,
            started,
            servers: lacking.into_iter().map(StoredServer::to_acp).collect(),
            secrets: KnownSecrets::new(list.iter().flat_map(StoredServer::secrets)),
        })
    }
}

/// The chat's folder, and the ones above it that count.
fn folders_of(folder: &Path) -> Vec<PathBuf> {
    places(folder).into_iter().map(|(place, _)| place).collect()
}

/// The list is empty until the first server is saved.
fn read_list(file: &Path) -> Result<Vec<StoredServer>, HelperError> {
    let text = match fs::read_to_string(file) {
        Ok(text) => text,
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(Vec::new()),
        Err(error) => return Err(HelperError::io("read", file)(error)),
    };
    serde_json::from_str(&text).map_err(|_| HelperError::BadServerList(file.to_path_buf()))
}

#[derive(Default)]
struct OwnServers {
    servers: Vec<OwnServer>,
    /// The files that are there and can't be read or understood.
    unreadable: Vec<PathBuf>,
}

/// Reads the names and the addresses of the servers in the agent's own config, for a chat in the first of these folders.
fn read_own_servers(agent: &dyn Agent, places: &[PathBuf], home: Option<&Path>) -> OwnServers {
    let folders: Vec<String> = places
        .iter()
        .map(|place| place.display().to_string())
        .collect();
    let files = agent.server_files();
    let in_home = home.map(|home| home.join(files.in_home));
    let in_folders = places.iter().map(|place| place.join(files.in_folder));

    let mut own = OwnServers::default();
    for file in in_home.into_iter().chain(in_folders) {
        let text = match read_config(&file) {
            Ok(text) => text,
            Err(error)
                if matches!(error.kind(), ErrorKind::NotFound | ErrorKind::NotADirectory) =>
            {
                continue;
            }
            Err(_) => {
                own.unreadable.push(file);
                continue;
            }
        };
        match agent.own_servers(&text, &folders) {
            Some(servers) => own.servers.extend(servers),
            None => own.unreadable.push(file),
        }
    }
    own
}

fn read_config(file: &Path) -> std::io::Result<String> {
    // Opening a pipe would wait for ever.
    if !fs::metadata(file)?.is_file() {
        return Err(ErrorKind::InvalidInput.into());
    }
    let mut text = String::new();
    let limit = LARGEST_CONFIG + 1;
    fs::File::open(file)?
        .take(limit)
        .read_to_string(&mut text)?;
    if text.len() as u64 > LARGEST_CONFIG {
        return Err(ErrorKind::FileTooLarge.into());
    }
    Ok(text)
}
