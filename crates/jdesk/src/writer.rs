//! The one thread that writes to the database, and the news it sends to every client.

use std::sync::{Arc, mpsc};

use jdesk_core::api::{Changed, HelperEvent, HelperMessage};
use jdesk_core::record::Patch;
use jdesk_store::{Database, StoreError, Written};
use tokio::sync::{broadcast, oneshot};
use tokio::task::JoinHandle;

use crate::error::HelperError;
use crate::upkeep::Upkeep;

/// How many messages a client may be behind before it has to catch up with `changes.since`.
const BROADCAST_ROOM: usize = 256;

enum Command {
    Write {
        patches: Vec<Patch>,
        reply: oneshot::Sender<Result<i64, StoreError>>,
    },
    Upkeep,
    Stop,
}

/// Sends commands to the writer thread, which carries them out one at a time.
#[derive(Clone)]
pub struct Writer {
    commands: mpsc::Sender<Command>,
    events: broadcast::Sender<Arc<HelperMessage>>,
}

impl Writer {
    /// Starts the thread. It gives the database back when it is told to stop.
    pub fn start(database: Database, upkeep: Upkeep) -> (Writer, JoinHandle<Database>) {
        let (commands, received) = mpsc::channel();
        let (events, _) = broadcast::channel(BROADCAST_ROOM);
        let sender = events.clone();
        let thread =
            tokio::task::spawn_blocking(move || run(database, &upkeep, &received, &sender));
        (Writer { commands, events }, thread)
    }

    /// Applies the patches as one write and returns its change number.
    pub async fn write(&self, patches: Vec<Patch>) -> Result<i64, HelperError> {
        let (reply, written) = oneshot::channel();
        self.send(Command::Write { patches, reply })?;
        let change = written.await.map_err(|_| HelperError::WriterStopped)??;
        Ok(change)
    }

    /// Asks for the background jobs that are due.
    pub fn run_upkeep(&self) -> Result<(), HelperError> {
        self.send(Command::Upkeep)
    }

    pub fn stop(&self) -> Result<(), HelperError> {
        self.send(Command::Stop)
    }

    /// Everything the writer tells clients from now on, in the order it happened.
    pub fn subscribe(&self) -> broadcast::Receiver<Arc<HelperMessage>> {
        self.events.subscribe()
    }

    fn send(&self, command: Command) -> Result<(), HelperError> {
        self.commands
            .send(command)
            .map_err(|_| HelperError::WriterStopped)
    }
}

fn run(
    mut database: Database,
    upkeep: &Upkeep,
    commands: &mpsc::Receiver<Command>,
    events: &broadcast::Sender<Arc<HelperMessage>>,
) -> Database {
    while let Ok(command) = commands.recv() {
        match command {
            Command::Write { patches, reply } => {
                let result = database.write(&patches).map(|written| {
                    let change = written.change;
                    announce(written, events);
                    change
                });
                // The caller may have gone. The write stands either way.
                let _ = reply.send(result);
            }
            Command::Upkeep => upkeep.run(&database),
            Command::Stop => break,
        }
    }
    database
}

/// `gone` goes first, so a client that drops a chat's rows does it before it gets the new ones.
fn announce(written: Written, events: &broadcast::Sender<Arc<HelperMessage>>) {
    let changed = HelperEvent::Changed(Changed {
        change: written.change,
        rows: written.rows,
    });
    let gone = written.gone.into_iter().map(HelperEvent::Gone);
    for event in gone.chain([changed]) {
        // Sending fails only when no client is connected.
        let _ = events.send(Arc::new(HelperMessage::new(event)));
    }
}
