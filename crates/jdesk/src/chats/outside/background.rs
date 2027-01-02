//! Reads the messages of the sessions that nobody has opened, so that every chat is in the list and Find has its text.
//!
//! It has a process of its own for each agent, so nothing that the user asks for waits for a read.

use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

use jdesk_core::api::{HelperEvent, OlderChats};
use jdesk_core::record::{Agent, OutsideSession, Table};
use serde_json::json;

use super::super::error::ChatError;
use super::super::{Services, patch};
use super::read::read_messages;
use crate::error::HelperError;

/// How long it waits before it looks again for free memory, or whether the user still asks the agent for something.
const PAUSE: Duration = Duration::from_millis(500);
/// How often the clients are told how far it is.
const TELL_EVERY: Duration = Duration::from_secs(2);

/// Reads one session after the other, unless that runs already or the user has turned it off. What is left when the helper
/// stops is read after the next list.
pub fn start(services: &Arc<Services>) {
    let outside = &services.outside;
    if !outside.reads_older.load(Ordering::Relaxed)
        || outside.is_reading.swap(true, Ordering::Relaxed)
    {
        return;
    }
    let services = Arc::clone(services);
    tokio::spawn(async move {
        if let Err(error) = read_all(&services).await {
            let log = &services.log;
            log.trouble("stopped reading the older chats", &error);
        }
        let outside = &services.outside;
        outside.is_reading.store(false, Ordering::Relaxed);
        services.writer.tell(HelperEvent::SettingsChanged);
    });
}

/// How far it is. `None` until an agent has been asked for its sessions.
pub async fn progress(services: &Services) -> Result<Option<OlderChats>, HelperError> {
    let agents = readable(services);
    if agents.is_empty() {
        return Ok(None);
    }
    let read = move |reader: &mut jdesk_store::Reader| reader.count_read(&agents);
    let (done, total) = services.readers.read(read).await?;
    Ok(Some(OlderChats { done, total }))
}

/// The agents that give a history without opening the session. A load would change the session's time.
fn readable(services: &Services) -> Vec<Agent> {
    let can_read = |agent: &Agent| services.outside.can_read(*agent);
    Agent::ALL.into_iter().filter(can_read).collect()
}

async fn read_all(services: &Services) -> Result<(), HelperError> {
    let mut unusable = Vec::new();
    let mut told_at = Instant::now();
    loop {
        let is_wanted = services.outside.reads_older.load(Ordering::Relaxed);
        if !is_wanted || services.places.is_closed() {
            return Ok(());
        }
        let mut agents = readable(services);
        agents.retain(|agent| !unusable.contains(agent));
        let next = services
            .readers
            .read(move |reader| reader.next_to_read(&agents));
        let Some(session) = next.await? else {
            return Ok(());
        };
        let agent = session.agent;
        let seat = services.outside.background_seat(agent);
        if services.outside.seat(agent).is_busy() {
            tokio::time::sleep(PAUSE).await;
            continue;
        }
        if !services.places.has_memory() {
            // The process may be what takes the memory.
            seat.clear().await?;
            tokio::time::sleep(PAUSE).await;
            continue;
        }
        let mut lease = match seat
            .take(services, Some(super::super::Reason::OutsideChats))
            .await
        {
            Ok(lease) => lease,
            Err(ChatError::LowMemory) => continue,
            Err(ChatError::Agent(crate::acp::AgentError::AutomaticStartLimit)) => {
                unusable.push(agent);
                continue;
            }
            Err(error) => {
                let log = &services.log;
                log.trouble(
                    &format!("{} can't read the older chats now", agent.title()),
                    &error,
                );
                unusable.push(agent);
                continue;
            }
        };
        match read_messages(services, &mut lease, &session).await {
            Ok(()) | Err(ChatError::SessionGone) => {}
            Err(error) if error.is_read_already() => {}
            Err(error) => note_failure(services, &session, &error).await?,
        }
        if told_at.elapsed() >= TELL_EVERY {
            told_at = Instant::now();
            services.writer.tell(HelperEvent::SettingsChanged);
        }
    }
}

/// The session is left alone until it changes.
async fn note_failure(
    services: &Services,
    session: &OutsideSession,
    error: &ChatError,
) -> Result<(), HelperError> {
    let log = &services.log;
    log.trouble(
        &format!(
            "could not read the messages of a session of {}",
            session.agent.title()
        ),
        &error,
    );
    let failed = json!({ "updated_when_failed": session.updated_at });
    let row = patch(Table::OutsideSession, &session.id, failed);
    services.writer.write(vec![row]).await?;
    Ok(())
}
