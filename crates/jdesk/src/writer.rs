//! The thread that writes the record, and the news it sends to every client.

use std::path::PathBuf;
use std::sync::Arc;
use std::sync::mpsc::{self, RecvTimeoutError};
use std::time::{Duration, Instant};

use jdesk_core::agent::{Account, Agent as AgentRules};
use jdesk_core::api::{Changed, HelperEvent, HelperMessage};
use jdesk_core::change::RecordWrite;
use jdesk_core::options::{Offer, chosen_options, session_options};
use jdesk_core::project_summary::ProjectSummary;
use jdesk_core::quota::MeterNews;
use jdesk_core::record::{Agent, Patch};
use jdesk_core::settings::Settings;
use jdesk_core::shared_server::SharedServer;
use jdesk_store::{
    Applied, ContentStore, Database, FoundFile, HistoryCopy, NewIDs, RebuiltChat, RecordWriter,
    Repo, StoreError, Written,
};
use tokio::sync::{broadcast, oneshot};
use tokio::task::JoinHandle;

use crate::clock;
use crate::error::HelperError;
use crate::log::Log;
use crate::random;
use crate::slow::Waits;

/// How many messages a client may be behind before it has to catch up with `changes.since`.
const BROADCAST_ROOM: usize = 256;
/// How long new text of a message waits before its row has it.
const SAVE_TEXT_EVERY: Duration = Duration::from_millis(250);

enum Command {
    Write {
        patches: Vec<Patch>,
        reply: oneshot::Sender<Result<i64, StoreError>>,
    },
    Record {
        writes: Vec<RecordWrite>,
        at: i64,
        reply: oneshot::Sender<Result<(), StoreError>>,
    },
    SaveUpload {
        bytes: Vec<u8>,
        reply: oneshot::Sender<Result<String, StoreError>>,
    },
    TrustFolder {
        folder: String,
        agent: Agent,
        listed: String,
        reply: oneshot::Sender<Result<(), StoreError>>,
    },
    SaveOffer {
        agent: Agent,
        offer: Offer,
        is_check: bool,
        reply: oneshot::Sender<Result<(), StoreError>>,
    },
    SaveAccount {
        agent: Agent,
        account: Account,
    },
    SaveMeters {
        agent: Agent,
        meters: Vec<MeterNews>,
        reply: oneshot::Sender<Result<(), StoreError>>,
    },
    SaveSignIn {
        agent: Agent,
        is_signed_in: bool,
        reply: oneshot::Sender<Result<(), StoreError>>,
    },
    SaveSettings {
        settings: Settings,
        reply: oneshot::Sender<Result<(), StoreError>>,
    },
    SetServerImage {
        server: String,
        hash: Option<String>,
        reply: oneshot::Sender<Result<(), StoreError>>,
    },
    ShareServer {
        shared: SharedServer,
        reply: oneshot::Sender<Result<(), StoreError>>,
    },
    StopSharingServer {
        server: String,
        reply: oneshot::Sender<Result<(), StoreError>>,
    },
    SetBackupFolder {
        folder: Option<PathBuf>,
        reply: oneshot::Sender<Result<(), StoreError>>,
    },
    SaveProjectSummary {
        summary: ProjectSummary,
        reply: oneshot::Sender<Result<bool, StoreError>>,
    },
    Project {
        repo: Repo,
        new_id: String,
        reply: oneshot::Sender<Result<String, StoreError>>,
    },
    KeepVersion {
        file: FoundFile,
        ids: NewIDs,
        reply: oneshot::Sender<Result<(), StoreError>>,
    },
    ReplaceChat {
        rebuilt: RebuiltChat,
        reply: oneshot::Sender<Result<(), StoreError>>,
    },
    AddHistory {
        copy: HistoryCopy,
        reply: oneshot::Sender<Result<(), StoreError>>,
    },
    DeleteChat {
        chat_id: String,
        reply: oneshot::Sender<Result<(), StoreError>>,
    },
    Stop,
}

/// A command on its way to the thread.
struct Sent {
    command: Command,
    at: Instant,
    /// Those of the request that sent it.
    waits: Option<Arc<Waits>>,
}

/// What the thread owns.
struct Work {
    database: Database,
    record: RecordWriter,
    contents: Arc<ContentStore>,
    log: Arc<Log>,
    events: broadcast::Sender<Arc<HelperMessage>>,
}

/// Sends commands to the writer thread, which carries them out one at a time.
#[derive(Clone)]
pub struct Writer {
    commands: mpsc::Sender<Sent>,
    events: broadcast::Sender<Arc<HelperMessage>>,
}

impl Writer {
    /// Starts the thread. It gives the database back when it is told to stop.
    pub fn start(
        database: Database,
        record: RecordWriter,
        contents: Arc<ContentStore>,
        log: Arc<Log>,
    ) -> (Writer, JoinHandle<Database>) {
        let (commands, received) = mpsc::channel();
        let (events, _) = broadcast::channel(BROADCAST_ROOM);
        let work = Work {
            database,
            record,
            contents,
            log,
            events: events.clone(),
        };
        let thread = tokio::task::spawn_blocking(move || work.run(&received));
        (Writer { commands, events }, thread)
    }

    /// Applies the patches as one write and returns its change number.
    pub async fn write(&self, patches: Vec<Patch>) -> Result<i64, HelperError> {
        let (reply, written) = oneshot::channel();
        self.send(Command::Write { patches, reply })?;
        let change = written.await.map_err(|_| HelperError::WriterStopped)??;
        Ok(change)
    }

    /// Carries out a chat's own writes in order. New text of a message counts as written once the thread holds it.
    /// `at` is the time in UTC milliseconds.
    pub async fn record(&self, writes: Vec<RecordWrite>, at: i64) -> Result<(), HelperError> {
        let (reply, written) = oneshot::channel();
        self.send(Command::Record { writes, at, reply })?;
        written.await.map_err(|_| HelperError::WriterStopped)??;
        Ok(())
    }

    /// Keeps a file that a client uploaded and gives its hash.
    pub async fn save_upload(&self, bytes: Vec<u8>) -> Result<String, HelperError> {
        let (reply, saved) = oneshot::channel();
        self.send(Command::SaveUpload { bytes, reply })?;
        let hash = saved.await.map_err(|_| HelperError::WriterStopped)??;
        Ok(hash)
    }

    /// Allows what the folder makes the agent run. `listed` is a hash of the list.
    pub async fn trust_folder(
        &self,
        folder: String,
        agent: Agent,
        listed: String,
    ) -> Result<(), HelperError> {
        let (reply, saved) = oneshot::channel();
        self.send(Command::TrustFolder {
            folder,
            agent,
            listed,
            reply,
        })?;
        saved.await.map_err(|_| HelperError::WriterStopped)??;
        Ok(())
    }

    /// Keeps what an agent offers, and tells every client when it changes.
    pub async fn save_offer(
        &self,
        agent: Agent,
        offer: Offer,
        is_check: bool,
    ) -> Result<(), HelperError> {
        let (reply, saved) = oneshot::channel();
        self.send(Command::SaveOffer {
            agent,
            offer,
            is_check,
            reply,
        })?;
        saved.await.map_err(|_| HelperError::WriterStopped)??;
        Ok(())
    }

    /// A session that gives no config options leaves the last offer alone.
    pub async fn observe_offer(
        &self,
        agent: &dyn AgentRules,
        config: &serde_json::Value,
    ) -> Result<(), HelperError> {
        if !config.is_array() {
            return Ok(());
        }
        let mut options = session_options(config);
        agent.complete_modes(&mut options.modes);
        let offer = Offer {
            options,
            commands: Vec::new(),
            chosen: chosen_options(config),
        };
        self.save_offer(agent.kind(), offer, false).await
    }

    pub fn save_account(&self, agent: Agent, account: Account) -> Result<(), HelperError> {
        self.send(Command::SaveAccount { agent, account })
    }

    /// Keeps the figures of a plan that an agent gave outside any chat, and tells every client that they are new.
    pub async fn save_meters(
        &self,
        agent: Agent,
        meters: Vec<MeterNews>,
    ) -> Result<(), HelperError> {
        let (reply, saved) = oneshot::channel();
        self.send(Command::SaveMeters {
            agent,
            meters,
            reply,
        })?;
        saved.await.map_err(|_| HelperError::WriterStopped)??;
        Ok(())
    }

    /// Keeps whether an agent's stored sign-in works. When that is news, every client is told that `agents.list` is new.
    pub async fn save_sign_in(&self, agent: Agent, is_signed_in: bool) -> Result<(), HelperError> {
        let (reply, saved) = oneshot::channel();
        self.send(Command::SaveSignIn {
            agent,
            is_signed_in,
            reply,
        })?;
        saved.await.map_err(|_| HelperError::WriterStopped)??;
        Ok(())
    }

    /// Keeps what the user has chosen.
    pub async fn save_settings(&self, settings: Settings) -> Result<(), HelperError> {
        let (reply, saved) = oneshot::channel();
        self.send(Command::SaveSettings { settings, reply })?;
        saved.await.map_err(|_| HelperError::WriterStopped)??;
        Ok(())
    }

    /// Replaces the image of the servers with this name, and tells every client. `None` takes it away.
    pub async fn set_server_image(
        &self,
        server: String,
        hash: Option<String>,
    ) -> Result<(), HelperError> {
        let (reply, saved) = oneshot::channel();
        self.send(Command::SetServerImage {
            server,
            hash,
            reply,
        })?;
        saved.await.map_err(|_| HelperError::WriterStopped)??;
        self.tell(HelperEvent::SettingsChanged);
        Ok(())
    }

    /// Switches a server of an agent on for every agent, and tells every client.
    pub async fn share_server(&self, shared: SharedServer) -> Result<(), HelperError> {
        let (reply, saved) = oneshot::channel();
        self.send(Command::ShareServer { shared, reply })?;
        saved.await.map_err(|_| HelperError::WriterStopped)??;
        self.tell(HelperEvent::SettingsChanged);
        Ok(())
    }

    /// Switches it off again.
    pub async fn stop_sharing_server(&self, server: String) -> Result<(), HelperError> {
        let (reply, saved) = oneshot::channel();
        self.send(Command::StopSharingServer { server, reply })?;
        saved.await.map_err(|_| HelperError::WriterStopped)??;
        self.tell(HelperEvent::SettingsChanged);
        Ok(())
    }

    pub async fn set_backup_folder(&self, folder: Option<PathBuf>) -> Result<(), HelperError> {
        let (reply, saved) = oneshot::channel();
        self.send(Command::SetBackupFolder { folder, reply })?;
        saved.await.map_err(|_| HelperError::WriterStopped)??;
        Ok(())
    }

    /// Puts the summary in place of the project's old one. Gives false when a chat that it was made from is gone.
    pub async fn save_project_summary(&self, summary: ProjectSummary) -> Result<bool, HelperError> {
        let (reply, saved) = oneshot::channel();
        self.send(Command::SaveProjectSummary { summary, reply })?;
        let is_saved = saved.await.map_err(|_| HelperError::WriterStopped)??;
        Ok(is_saved)
    }

    /// The ID of the repo's project, which is made when the repo is new.
    pub async fn project_of(&self, repo: Repo) -> Result<String, HelperError> {
        let new_id = random::uuid()?;
        let (reply, found) = oneshot::channel();
        self.send(Command::Project {
            repo,
            new_id,
            reply,
        })?;
        let id = found.await.map_err(|_| HelperError::WriterStopped)??;
        Ok(id)
    }

    /// Keeps the content of an artefact as a new version, unless it is that of the newest one.
    pub async fn keep_version(&self, file: FoundFile) -> Result<(), HelperError> {
        let ids = NewIDs {
            artefact: random::uuid()?,
            version: random::uuid()?,
        };
        let (reply, kept) = oneshot::channel();
        self.send(Command::KeepVersion { file, ids, reply })?;
        kept.await.map_err(|_| HelperError::WriterStopped)??;
        Ok(())
    }

    /// Puts the rows of a rebuilt chat in the place of its old ones.
    pub async fn replace_chat(&self, rebuilt: RebuiltChat) -> Result<(), HelperError> {
        let (reply, replaced) = oneshot::channel();
        self.send(Command::ReplaceChat { rebuilt, reply })?;
        replaced.await.map_err(|_| HelperError::WriterStopped)??;
        Ok(())
    }

    /// Puts a history from outside jdesk in its chat.
    pub async fn add_history(&self, copy: HistoryCopy) -> Result<(), HelperError> {
        let (reply, added) = oneshot::channel();
        self.send(Command::AddHistory { copy, reply })?;
        added.await.map_err(|_| HelperError::WriterStopped)??;
        Ok(())
    }

    /// Deletes the rows of a chat and of the chats that its turns started.
    pub async fn delete_chat(&self, chat_id: String) -> Result<(), HelperError> {
        let (reply, deleted) = oneshot::channel();
        self.send(Command::DeleteChat { chat_id, reply })?;
        deleted.await.map_err(|_| HelperError::WriterStopped)??;
        Ok(())
    }

    pub fn stop(&self) -> Result<(), HelperError> {
        self.send(Command::Stop)
    }

    /// Everything the writer tells clients from now on, in the order it happened.
    pub fn subscribe(&self) -> broadcast::Receiver<Arc<HelperMessage>> {
        self.events.subscribe()
    }

    /// Whether a client is connected.
    pub fn has_clients(&self) -> bool {
        self.events.receiver_count() > 0
    }

    /// Tells every client something that is no write to the database.
    pub fn tell(&self, event: HelperEvent) {
        // Sending fails only when no client is connected.
        let _ = self.events.send(Arc::new(HelperMessage::new(event)));
    }

    fn send(&self, command: Command) -> Result<(), HelperError> {
        let sent = Sent {
            command,
            at: Instant::now(),
            waits: Waits::current(),
        };
        self.commands
            .send(sent)
            .map_err(|_| HelperError::WriterStopped)
    }
}

impl Work {
    fn run(mut self, commands: &mpsc::Receiver<Sent>) -> Database {
        let mut text_saved_at = Instant::now();
        loop {
            let sent = if self.record.has_unsaved_text() {
                let wait = SAVE_TEXT_EVERY.saturating_sub(text_saved_at.elapsed());
                match commands.recv_timeout(wait) {
                    Ok(sent) => Some(sent),
                    Err(RecvTimeoutError::Timeout) => None,
                    Err(RecvTimeoutError::Disconnected) => break,
                }
            } else {
                match commands.recv() {
                    Ok(sent) => Some(sent),
                    Err(mpsc::RecvError) => break,
                }
            };
            if let Some(Sent { command, at, waits }) = sent {
                if let Some(waits) = waits {
                    waits.add_writer(at.elapsed());
                }
                if matches!(command, Command::Stop) {
                    break;
                }
                self.carry_out(command);
            }
            if text_saved_at.elapsed() >= SAVE_TEXT_EVERY {
                self.save_text();
                text_saved_at = Instant::now();
            }
        }
        self.save_text();
        self.database
    }

    fn carry_out(&mut self, command: Command) {
        match command {
            Command::Write { patches, reply } => {
                let result = self.database.write(&patches).map(|written| {
                    let change = written.change;
                    self.announce(written);
                    change
                });
                // The caller may have gone. The write stands either way.
                let _ = reply.send(result);
            }
            Command::Record { writes, at, reply } => {
                let result = self.record.apply(&mut self.database, writes, at);
                let result = result.map(|applied| {
                    for one in applied {
                        match one {
                            Applied::Written(written) => self.announce(written),
                            Applied::Streamed(stream) => self.send(HelperEvent::Stream(stream)),
                            Applied::AccountChanged => self.send(HelperEvent::AgentsChanged),
                        }
                    }
                });
                let _ = reply.send(result);
            }
            Command::SaveUpload { bytes, reply } => {
                let at = clock::now_milliseconds();
                let saved = self.contents.save_upload(&self.database, &bytes, at);
                let _ = reply.send(saved);
            }
            Command::TrustFolder {
                folder,
                agent,
                listed,
                reply,
            } => {
                let at = clock::now_milliseconds();
                let _ = reply.send(self.database.trust_folder(&folder, agent, &listed, at));
            }
            Command::SaveOffer {
                agent,
                offer,
                is_check,
                reply,
            } => {
                let at = clock::now_milliseconds();
                let saved = self.database.save_offer(agent, &offer, is_check, at);
                let _ = reply.send(saved.map(|changed| {
                    if changed {
                        self.send(HelperEvent::AgentsChanged);
                    }
                }));
            }
            Command::SaveAccount { agent, account } => {
                match self
                    .database
                    .save_agent_account(agent, &account, clock::now_milliseconds())
                {
                    Ok(true) => self.send(HelperEvent::AgentsChanged),
                    Ok(false) => {}
                    Err(error) => self.log.failure("could not save an agent's plan", &error),
                }
            }
            Command::SaveMeters {
                agent,
                meters,
                reply,
            } => {
                let at = clock::now_milliseconds();
                let saved = self.database.save_plan_meters(agent, &meters, at);
                if saved.is_ok() {
                    self.send(HelperEvent::QuotaChanged);
                }
                let _ = reply.send(saved);
            }
            Command::SaveSignIn {
                agent,
                is_signed_in,
                reply,
            } => {
                let at = clock::now_milliseconds();
                let saved = self.database.save_sign_in(agent, is_signed_in, at);
                let _ = reply.send(saved.map(|is_news| {
                    if is_news {
                        self.send(HelperEvent::AgentsChanged);
                    }
                }));
            }
            Command::SaveSettings { settings, reply } => {
                let _ = reply.send(self.database.save_settings(&settings));
            }
            Command::SetServerImage {
                server,
                hash,
                reply,
            } => {
                let _ = reply.send(self.database.set_server_image(&server, hash.as_deref()));
            }
            Command::ShareServer { shared, reply } => {
                let _ = reply.send(self.database.share_server(&shared));
            }
            Command::StopSharingServer { server, reply } => {
                let _ = reply.send(self.database.stop_sharing_server(&server));
            }
            Command::SetBackupFolder { folder, reply } => {
                let _ = reply.send(self.database.set_backup_folder(folder.as_deref()));
            }
            Command::SaveProjectSummary { summary, reply } => {
                let _ = reply.send(self.database.save_project_summary(&summary));
            }
            Command::Project {
                repo,
                new_id,
                reply,
            } => {
                let found = self.database.project_of(&repo, new_id);
                let _ = reply.send(found.map(|(id, written)| {
                    written.into_iter().for_each(|one| self.announce(one));
                    id
                }));
            }
            Command::KeepVersion { file, ids, reply } => {
                let at = clock::now_milliseconds();
                let kept = self.database.keep_version(&self.contents, &file, ids, at);
                let _ = reply.send(kept.map(|written| {
                    written.into_iter().for_each(|one| self.announce(one));
                }));
            }
            Command::ReplaceChat { rebuilt, reply } => {
                let replaced = self.database.replace_chat(&rebuilt);
                let _ = reply.send(replaced.map(|written| self.announce(written)));
            }
            Command::AddHistory { copy, reply } => {
                let added = self.database.add_history(&copy);
                let _ = reply.send(added.map(|written| self.announce(written)));
            }
            Command::DeleteChat { chat_id, reply } => {
                let deleted = self.database.delete_chat(&chat_id);
                let _ = reply.send(deleted.map(|written| self.announce(written)));
            }
            Command::Stop => {}
        }
    }

    fn save_text(&mut self) {
        match self.record.save_growing(&mut self.database) {
            Ok(written) => written.into_iter().for_each(|one| self.announce(one)),
            Err(error) => {
                self.log
                    .failure("could not save the text of a message", &error);
            }
        }
    }

    /// `gone` goes first, so a client that drops a chat's rows does it before it gets the new ones.
    fn announce(&self, written: Written) {
        for gone in written.gone {
            self.send(HelperEvent::Gone(gone));
        }
        self.send(HelperEvent::Changed(Changed {
            change: written.change,
            rows: written.rows,
        }));
    }

    fn send(&self, event: HelperEvent) {
        // Sending fails only when no client is connected.
        let _ = self.events.send(Arc::new(HelperMessage::new(event)));
    }
}
