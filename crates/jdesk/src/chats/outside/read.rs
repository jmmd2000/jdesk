//! Brings the history of a session from outside into a chat of its own.

use std::collections::BTreeSet;
use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::Ordering;

use jdesk_core::outside::{HistoryPlace, HistoryReader};
use jdesk_core::record::{Agent, OutsideSession, Segment, SegmentSource, Table};
use jdesk_core::recorder::{NextPositions, Recorder};
use jdesk_store::{LARGEST_WRITE, NewHistory, ResumePoint};
use serde_json::{Value, json};

use super::super::error::ChatError;
use super::super::{Services, agents, patch};
use super::list;
use super::seat::{Answered, Lease, Seat, Urgency};
use crate::acp::{AgentError, error_value, refused};
use crate::clock;
use crate::error::HelperError;
use crate::random;

/// A session's history, as the agent sent it.
struct History {
    updates: Vec<String>,
    source: SegmentSource,
    /// Where the next read goes on.
    cursor: Option<String>,
}

/// Brings the session in for a user who waits. Gives the ID of its chat.
pub async fn read(services: &Services, id: &str) -> Result<String, ChatError> {
    let session = find(services, id).await?.ok_or(ChatError::SessionGone)?;
    let seat = services.outside.seat(session.agent);
    let lease = seat.take(services, Urgency::UserWaits).await?;
    let mut lease = lease.ok_or(ChatError::Stopping)?;
    // Another one may have brought it in while this one waited for the agent.
    let session = find(services, id).await?.ok_or(ChatError::SessionGone)?;
    bring_in(services, &mut lease, session).await
}

async fn find(services: &Services, id: &str) -> Result<Option<OutsideSession>, HelperError> {
    let id = id.to_string();
    let read = move |reader: &mut jdesk_store::Reader| reader.outside_session(&id);
    let session = services.readers.read(read).await?;
    Ok(session.filter(|session| !session.hidden))
}

/// Reads every session that is not a chat yet and every chat whose session has changed since, on a task of its own.
/// A session of an agent that has to open it for that is left until the user asks for it.
pub fn read_in_background(services: &Arc<Services>) {
    let is_reading = &services.outside.is_reading;
    if is_reading.swap(true, Ordering::Relaxed) {
        return;
    }
    let services = Arc::clone(services);
    tokio::spawn(async move {
        let mut tried = BTreeSet::new();
        let count = loop {
            match read_waiting(&services, &mut tried).await {
                // More may have been listed meanwhile.
                Ok(count) if count > 0 => {}
                Ok(_) => break tried.len(),
                Err(error) => {
                    let log = &services.log;
                    log.error(&format!("stopped reading chats from outside: {error}"));
                    break tried.len();
                }
            }
        };
        if count > 0 {
            let log = &services.log;
            log.info(&format!("went over {count} chats from outside"));
        }
        let is_reading = &services.outside.is_reading;
        is_reading.store(false, Ordering::Relaxed);
    });
}

/// Gives how many sessions it went over. One that fails is tried again after the next list.
async fn read_waiting(
    services: &Services,
    tried: &mut BTreeSet<String>,
) -> Result<usize, HelperError> {
    let mut count = 0;
    for kind in Agent::ALL {
        let seat = services.outside.seat(kind);
        // It is known from the list whether the agent has to open a session for its history.
        if !seat.can_read() {
            continue;
        }
        let read = services
            .readers
            .read(move |reader| reader.outside_sessions(kind));
        for session in read.await? {
            let is_due = !session.hidden && session.updated_when_read != Some(session.updated_at);
            if !is_due || !tried.insert(session.id.clone()) {
                continue;
            }
            count += 1;
            if let Err(error) = read_due(services, seat, &session.id).await {
                let log = &services.log;
                log.warn(&format!(
                    "could not read a chat of {}: {error}",
                    kind.title()
                ));
            }
        }
    }
    Ok(count)
}

/// The agent is free again between two reads, for a user who waits.
async fn read_due(services: &Services, seat: &Seat, id: &str) -> Result<(), ChatError> {
    let lease = seat.wait(services).await?;
    let mut lease = lease.ok_or(ChatError::Stopping)?;
    if let Some(session) = find(services, id).await? {
        bring_in(services, &mut lease, session).await?;
    }
    Ok(())
}

async fn bring_in(
    services: &Services,
    lease: &mut Lease,
    session: OutsideSession,
) -> Result<String, ChatError> {
    let chat = match session.chat_id.clone() {
        Some(id) => {
            let read = services
                .readers
                .read(move |reader| reader.resume_point(&id));
            read.await?
        }
        None => None,
    };
    match &chat {
        // jdesk goes on with a copy of it, which has left the session behind.
        Some(chat) if chat.segment.source == SegmentSource::Live => {
            let seen = json!({ "updated_when_read": session.updated_at });
            let row = patch(Table::OutsideSession, &session.id, seen);
            services.writer.write(vec![row]).await?;
        }
        Some(chat) if chat.segment.read_cursor.is_some() => {
            let segment = &chat.segment;
            match catch_up(services, lease, &session, segment, session.updated_at).await {
                // The agent does not know the place any more, so the whole history is read again.
                Err(ChatError::Agent(AgentError::Refused { .. })) => {
                    return add(services, lease, &session, Some(chat)).await;
                }
                caught_up => caught_up?,
            }
        }
        _ => return add(services, lease, &session, chat.as_ref()).await,
    }
    Ok(session.chat_id.unwrap_or_default())
}

/// Adds what is new in the session to the chat's segment. `at` is the time that it gets.
pub async fn catch_up(
    services: &Services,
    lease: &mut Lease,
    session: &OutsideSession,
    segment: &Segment,
    at: i64,
) -> Result<(), ChatError> {
    let Some(cursor) = &segment.read_cursor else {
        return Ok(());
    };
    let from = json!({ "type": "cursor", "cursorId": cursor });
    let History {
        updates, cursor, ..
    } = read_from(services, lease, session, from).await?;

    let (segment_id, session_id) = (segment.id.clone(), session.session_id.clone());
    let chat_id = segment.chat_id.clone();
    let read = services.readers.read(move |reader| {
        let place = reader.history_place(&segment_id, &session_id)?;
        Ok((place, reader.resume_point(&chat_id)?))
    });
    let (place, resume) = read.await?;
    let next = resume.ok_or(ChatError::UnknownChat)?.next;
    let mut reader = history_reader(session, &segment.chat_id, &segment.id, next, place);
    let mut writes: Vec<_> = updates
        .iter()
        .flat_map(|line| reader.read(line, at))
        .collect();
    writes.extend(reader.finish(at));
    while !writes.is_empty() {
        let rest = writes.split_off(writes.len().min(LARGEST_WRITE));
        services.writer.record(writes, at).await?;
        writes = rest;
    }
    if cursor == segment.read_cursor && session.updated_when_read == Some(session.updated_at) {
        return Ok(());
    }
    let read = json!({ "read_cursor": cursor, "next_line": reader.next_line() });
    let seen = json!({ "updated_when_read": session.updated_at });
    let rows = vec![
        patch(Table::Segment, &segment.id, read),
        patch(Table::OutsideSession, &session.id, seen),
    ];
    services.writer.write(rows).await?;
    Ok(())
}

/// Adds the whole history as a new segment, to a new chat or to the one that has an older copy of it.
async fn add(
    services: &Services,
    lease: &mut Lease,
    session: &OutsideSession,
    chat: Option<&ResumePoint>,
) -> Result<String, ChatError> {
    let mut session = session.clone();
    let history = if services.outside.seat(session.agent).can_read() {
        let from = json!({ "type": "start" });
        read_from(services, lease, &session, from).await?
    } else {
        load(services, lease, &session).await?
    };
    let mut seen = json!({});
    if history.source == SegmentSource::Load {
        // The load itself can move the time.
        let listed = list::ask(lease).await?;
        let listed = listed
            .into_iter()
            .find(|listed| listed.session_id == session.session_id);
        if let Some(listed) = listed {
            session.updated_at = listed.updated_at;
        }
        seen["updated_after_load"] = json!(session.updated_at);
    }

    let at = match session.updated_at {
        0 => clock::now_milliseconds(),
        updated_at => updated_at,
    };
    let chat_id = match chat {
        Some(chat) => chat.chat.id.clone(),
        None => random::uuid()?,
    };
    let segment_id = random::uuid()?;
    let next = NextPositions {
        thread: chat.map_or(1, |chat| chat.next.thread),
        turn: 1,
    };
    let place = HistoryPlace::default();
    let mut reader = history_reader(&session, &chat_id, &segment_id, next, place);
    let mut writes: Vec<_> = history
        .updates
        .iter()
        .flat_map(|line| reader.read(line, at))
        .collect();
    writes.extend(reader.finish(at));

    let mut chat_fields = json!({ "last_activity_at": at });
    if chat.is_none() {
        chat_fields = json!({
            "project_id": session.project_id,
            "folder": session.folder,
            "title": session.title,
            "origin": "outside",
            "created_at": at,
            "last_activity_at": at,
        });
    }
    let segment_fields = json!({
        "chat_id": chat_id,
        "position": chat.map_or(1, |chat| chat.segment.position + 1),
        "agent": session.agent,
        "session_id": session.session_id,
        "source": history.source,
        "read_cursor": history.cursor,
        "read_short": reader.starts_part_way(),
        "next_line": reader.next_line(),
        "started_at": at,
    });
    seen["chat_id"] = json!(chat_id);
    seen["updated_at"] = json!(session.updated_at);
    seen["updated_when_read"] = json!(session.updated_at);
    let history = NewHistory {
        chat: patch(Table::Chat, &chat_id, chat_fields),
        segment: patch(Table::Segment, &segment_id, segment_fields),
        session: patch(Table::OutsideSession, &session.id, seen),
        replaces: chat.map(|chat| chat.segment.id.clone()),
    };
    let (data, contents) = (services.data.clone(), Arc::clone(&services.contents));
    let built =
        tokio::task::spawn_blocking(move || history.build(&data, &contents, writes, at)).await;
    let copy = built.map_err(HelperError::Task)?;
    let copy = copy.map_err(HelperError::Store)?;
    services.writer.add_history(copy).await?;
    Ok(chat_id)
}

fn history_reader(
    session: &OutsideSession,
    chat_id: &str,
    segment_id: &str,
    next: NextPositions,
    place: HistoryPlace,
) -> HistoryReader {
    HistoryReader::new(
        agents::reader(session.agent),
        Recorder::new(chat_id.to_string(), segment_id.to_string(), next),
        segment_id.to_string(),
        session.session_id.clone(),
        place,
    )
}

/// Asks for the history without opening the session. Nothing of the folder runs, and nothing is written.
async fn read_from(
    services: &Services,
    lease: &mut Lease,
    session: &OutsideSession,
    from: Value,
) -> Result<History, ChatError> {
    let params = json!({
        "sessionId": session.session_id,
        "cwd": session.folder,
        "replayFrom": from,
    });
    let answered = lease.ask("_session/read", params).await?;
    let (updates, reply) = opened(services, lease, session, answered).await?;
    Ok(History {
        updates,
        source: SegmentSource::Read,
        cursor: reply["cursorId"].as_str().map(str::to_string),
    })
}

/// Opens the session, which makes the agent send its history, and closes it again.
async fn load(
    services: &Services,
    lease: &mut Lease,
    session: &OutsideSession,
) -> Result<History, ChatError> {
    let folder = Path::new(&session.folder);
    if !folder.is_dir() {
        return Err(ChatError::FolderMissing(folder.to_path_buf()));
    }
    if !services.trust.allows(lease.agent.clone(), folder).await? {
        return Err(ChatError::FolderNotTrusted);
    }
    let params = json!({
        "sessionId": session.session_id,
        "cwd": session.folder,
        "mcpServers": [],
    });
    let answered = lease.ask("session/load", params).await?;
    let (updates, _) = opened(services, lease, session, answered).await?;
    let close = json!({ "sessionId": session.session_id });
    // The history is here already, so a refusal loses nothing.
    lease.ask("session/close", close).await?;
    Ok(History {
        updates,
        source: SegmentSource::Load,
        cursor: None,
    })
}

/// The updates and the reply. A session that is gone is hidden, unless it is a chat.
async fn opened(
    services: &Services,
    lease: &Lease,
    session: &OutsideSession,
    Answered { reply, updates }: Answered,
) -> Result<(Vec<String>, Value), ChatError> {
    let error = match reply {
        Ok(reply) => return Ok((updates, reply)),
        Err(error) => error,
    };
    if !lease.agent.session_is_gone(&error_value(&error)) {
        let refused = refused(lease.agent.as_ref(), "to read the chat")(error);
        return Err(refused.into());
    }
    if session.chat_id.is_none() {
        services.writer.write(vec![list::hide(session)]).await?;
    }
    Err(ChatError::SessionGone)
}
