//! Brings the history of a session from outside into a chat of its own.

use std::path::Path;
use std::sync::Arc;

use jdesk_core::known::{IDs, News, leave_out_known};
use jdesk_core::outside::{HistoryPlace, HistoryReader, is_said_in};
use jdesk_core::record::{OutsideSession, Segment, SegmentSource, Table};
use jdesk_core::recorder::{NextPositions, Recorder};
use jdesk_store::{LARGEST_WRITE, NewHistory, ResumePoint};
use serde_json::{Value, json};

use super::super::error::ChatError;
use super::super::{Services, agents, patch};
use super::list;
use super::seat::{Answered, Lease};
use crate::acp::{AgentError, Filter, error_value, refused};
use crate::clock;
use crate::error::HelperError;
use crate::random;

/// How often a session is loaded at most before what came is taken.
const MOST_LOADS: usize = 3;
/// How far the clock may have jumped back during a load.
const CLOCK_JUMP_MILLISECONDS: i64 = 60_000;

/// A session's history, as the agent sent it.
struct History {
    updates: Vec<String>,
    source: SegmentSource,
    /// Where the next read goes on.
    cursor: Option<String>,
    /// The agent's time for the session after a load, which can move it.
    updated_at: Option<i64>,
    /// Whether the rest of the history was left out.
    messages_only: bool,
}

/// Where a history goes in a chat that is there already.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Place {
    /// After what the chat has.
    After,
    /// In the place of the newest part, which is an older copy of it.
    Instead,
}

/// What became of a session that the user opened.
pub enum Opened {
    /// It is the chat with this ID now.
    New(String),
    /// It was a chat already, and what is new in it has not been looked for.
    Known(String),
}

/// Brings the session in for a user who waits.
pub async fn read(services: &Services, id: &str) -> Result<Opened, ChatError> {
    let session = find(services, id).await?.ok_or(ChatError::SessionGone)?;
    if let Some(chat_id) = session.chat_id {
        return Ok(Opened::Known(chat_id));
    }
    let seat = services.outside.seat(session.agent);
    let mut lease = seat.take(services, None).await?;
    // Another one may have brought it in while this one waited for the agent.
    let session = find(services, id).await?.ok_or(ChatError::SessionGone)?;
    match session.chat_id.clone() {
        Some(chat_id) => Ok(Opened::Known(chat_id)),
        None => match add(services, &mut lease, &session, None).await {
            Ok(chat_id) => Ok(Opened::New(chat_id)),
            // The background has read its messages meanwhile.
            Err(error) if error.is_read_already() => {
                let session = find(services, id).await?.ok_or(ChatError::SessionGone)?;
                let chat_id = session.chat_id.ok_or(ChatError::SessionGone)?;
                Ok(Opened::Known(chat_id))
            }
            Err(error) => Err(error),
        },
    }
}

/// Brings in what the user and the agent said in a session, and nothing else, for the list and for Find. `lease` is that of
/// the background.
pub async fn read_messages(
    services: &Services,
    lease: &mut Lease,
    session: &OutsideSession,
) -> Result<(), ChatError> {
    let chat = match session.chat_id.clone() {
        Some(id) => {
            let read = services
                .readers
                .read(move |reader| reader.resume_point(&id));
            read.await?
        }
        None => None,
    };
    let params = json!({
        "sessionId": session.session_id,
        "cwd": session.folder,
        "replayFrom": { "type": "start" },
    });
    let session_id = session.session_id.clone();
    let is_said: Filter = Box::new(move |message| is_said_in(message, &session_id));
    let answered = lease
        .ask_and_keep("_session/read", params, Some(is_said))
        .await?;
    let (updates, _) = opened(services, lease, session, answered).await?;
    let history = History {
        updates,
        source: SegmentSource::Read,
        // What comes later is not all that is missing, so there is no place to go on from.
        cursor: None,
        updated_at: None,
        messages_only: true,
    };
    let at = time_of(session, chat.as_ref());
    save_history(
        services,
        session,
        chat.as_ref(),
        history,
        at,
        Place::Instead,
    )
    .await?;
    Ok(())
}

/// Makes a chat with nothing in it of a session that was not read. It is read when it is opened.
pub async fn add_unread(services: &Services, id: &str) -> Result<Opened, ChatError> {
    let session = find(services, id).await?.ok_or(ChatError::SessionGone)?;
    if let Some(chat_id) = session.chat_id {
        return Ok(Opened::Known(chat_id));
    }
    let source = if services.outside.can_read(session.agent) {
        SegmentSource::Read
    } else {
        SegmentSource::Load
    };
    let history = History {
        updates: Vec::new(),
        source,
        cursor: None,
        // It has never been read, so any time of the session is newer.
        updated_at: Some(0),
        messages_only: true,
    };
    let at = time_of(&session, None);
    let chat_id = save_history(services, &session, None, history, at, Place::Instead).await?;
    Ok(Opened::New(chat_id))
}

/// The time that a session gives its chat in the list. A chat never goes back in time.
fn time_of(session: &OutsideSession, chat: Option<&ResumePoint>) -> i64 {
    match (session.updated_at, chat) {
        (0, None) => clock::now_milliseconds(),
        (listed, None) => listed,
        (listed, Some(chat)) => listed.max(chat.chat.last_activity_at),
    }
}

async fn find(services: &Services, id: &str) -> Result<Option<OutsideSession>, HelperError> {
    let id = id.to_string();
    let read = move |reader: &mut jdesk_store::Reader| reader.outside_session(&id);
    let session = services.readers.read(read).await?;
    Ok(session.filter(|session| !session.hidden))
}

/// Brings in what is new in the session of a chat whose newest part was read. The chat's own task calls it, so nothing
/// else adds to the chat meanwhile. A session that has to be loaded is loaded only when its time has changed, or when
/// `is_forced`.
pub async fn bring_in(
    services: &Services,
    chat: &ResumePoint,
    session: &OutsideSession,
    is_forced: bool,
    reason: Option<super::super::Reason>,
) -> Result<(), ChatError> {
    let mut lease = services
        .outside
        .seat(session.agent)
        .take(services, reason)
        .await?;
    let segment = &chat.segment;
    if segment.messages_only {
        add(services, &mut lease, session, Some(chat)).await?;
        return Ok(());
    }
    if segment.read_cursor.is_some() {
        let at = time_of_news(session);
        match catch_up(services, &mut lease, session, segment, at).await {
            // The agent does not know the place any more, so the whole history is read again.
            Err(ChatError::Agent(AgentError::Refused { .. })) => {}
            caught_up => return caught_up,
        }
    } else if !is_forced && has_same_time(&mut lease, session).await? {
        return Ok(());
    }
    if !has_own_part(services, chat, session).await? {
        add(services, &mut lease, session, Some(chat)).await?;
        return Ok(());
    }
    // A new copy in the place of the old ones would have jdesk's own turns twice.
    let found = compare(services, &mut lease, chat, session, None).await?;
    found.save(services, chat, session).await
}

/// The time of what is new in a session: that of the session when its agent has told a newer one, or else now.
fn time_of_news(session: &OutsideSession) -> i64 {
    let is_told = session
        .updated_when_read
        .is_some_and(|read| session.updated_at > read);
    if is_told {
        session.updated_at
    } else {
        clock::now_milliseconds()
    }
}

async fn has_own_part(
    services: &Services,
    chat: &ResumePoint,
    session: &OutsideSession,
) -> Result<bool, HelperError> {
    let (chat_id, session_id) = (chat.chat.id.clone(), session.session_id.clone());
    let readers = &services.readers;
    readers
        .read(move |reader| reader.has_own_part(&chat_id, &session_id))
        .await
}

/// Whether the session has not changed since it was last brought in, by the agent's own time for it.
async fn has_same_time(lease: &mut Lease, session: &OutsideSession) -> Result<bool, ChatError> {
    let listed = listed_time(lease, session).await?;
    Ok(listed.is_some() && listed == session.updated_when_read)
}

async fn listed_time(
    lease: &mut Lease,
    session: &OutsideSession,
) -> Result<Option<i64>, ChatError> {
    let listed = list::ask(lease).await?;
    let own = listed
        .into_iter()
        .find(|listed| listed.session_id == session.session_id);
    Ok(own.map(|listed| listed.updated_at))
}

/// What a session has that its chat does not.
#[derive(Default)]
pub struct Found {
    news: News,
    /// The agent no longer knows the place of the last read, so its history is another one now.
    is_other_history: bool,
    /// Where the next read goes on. `None` when nothing was read.
    read: Option<History>,
}

impl Found {
    pub fn has_messages(&self) -> bool {
        self.news.has_messages
    }

    pub fn is_other_history(&self) -> bool {
        self.is_other_history
    }

    /// Whether this read settled the history without adding a segment.
    pub fn confirms_history(&self) -> bool {
        self.read
            .as_ref()
            .is_some_and(|history| history.source == SegmentSource::Read)
            && !self.news.is_unsettled
            && !self.has_messages()
            && !self.is_other_history()
    }

    /// Adds the news as a part of its own after the chat's newest one. With no news only the place is kept.
    pub async fn save(
        self,
        services: &Services,
        chat: &ResumePoint,
        session: &OutsideSession,
    ) -> Result<(), ChatError> {
        let Some(mut history) = self.read.filter(|_| !self.news.is_unsettled) else {
            return Ok(());
        };
        let mut session = session.clone();
        session.updated_at = history.updated_at.unwrap_or(session.updated_at);
        if self.news.has_messages {
            history.updates = self.news.updates;
            let at = time_of_news(&session).max(chat.chat.last_activity_at);
            save_history(services, &session, Some(chat), history, at, Place::After).await?;
            return Ok(());
        }
        let is_same = history.cursor == chat.segment.read_cursor
            && session.updated_when_read == Some(session.updated_at);
        if is_same {
            return Ok(());
        }
        let read = json!({ "read_cursor": history.cursor });
        let seen = json!({ "updated_when_read": session.updated_at });
        let rows = vec![
            patch(Table::Segment, &chat.segment.id, read),
            patch(Table::OutsideSession, &session.id, seen),
        ];
        services.writer.write(rows).await?;
        Ok(())
    }
}

/// Looks for what other programs have added to a session in which jdesk has run turns. It changes nothing.
pub async fn find_news(
    services: &Services,
    chat: &ResumePoint,
    session: &OutsideSession,
    reason: Option<super::super::Reason>,
) -> Result<Found, ChatError> {
    let mut lease = services
        .outside
        .seat(session.agent)
        .take(services, reason)
        .await?;
    if !services.outside.seat(session.agent).can_read() {
        if has_same_time(&mut lease, session).await? {
            return Ok(Found::default());
        }
        return compare(services, &mut lease, chat, session, None).await;
    }
    let Some(cursor) = &chat.segment.read_cursor else {
        return compare(services, &mut lease, chat, session, None).await;
    };
    match compare(services, &mut lease, chat, session, Some(cursor)).await {
        Err(ChatError::Agent(AgentError::Refused { .. })) => {
            let found = compare(services, &mut lease, chat, session, None).await?;
            Ok(Found {
                is_other_history: true,
                ..found
            })
        }
        found => found,
    }
}

/// Reads the session from the cursor, or all of it, and leaves out what the chat has already.
async fn compare(
    services: &Services,
    lease: &mut Lease,
    chat: &ResumePoint,
    session: &OutsideSession,
    cursor: Option<&String>,
) -> Result<Found, ChatError> {
    let can_read = services.outside.seat(session.agent).can_read();
    let mut history = if can_read {
        let from = match cursor {
            Some(cursor) => json!({ "type": "cursor", "cursorId": cursor }),
            None => json!({ "type": "start" }),
        };
        read_from(services, lease, session, from).await?
    } else {
        load(services, lease, session).await?
    };
    if history.updates.is_empty() {
        return Ok(Found {
            read: Some(history),
            ..Found::default()
        });
    }
    let ids = if can_read { IDs::Unique } else { IDs::Steps };
    let (chat_id, session_id) = (chat.chat.id.clone(), session.session_id.clone());
    let read =
        move |reader: &mut jdesk_store::Reader| reader.known_items(&chat_id, &session_id, ids);
    let known = services.readers.read(read).await?;
    let agent = agents::reader(session.agent);
    let news = leave_out_known(
        agent.as_ref(),
        &session.session_id,
        &history.updates,
        &known,
        ids,
    );
    history.updates = Vec::new();
    Ok(Found {
        news,
        is_other_history: false,
        read: Some(history),
    })
}

/// Adds what is new in the session to the chat's segment. `at` is the time that it gets.
async fn catch_up(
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
    session.updated_at = history.updated_at.unwrap_or(session.updated_at);
    let at = time_of(&session, chat);
    save_history(services, &session, chat, history, at, Place::Instead).await
}

/// Makes the rows of the history and saves them, all or none. Gives the ID of the chat. `at` is the time of the turns.
async fn save_history(
    services: &Services,
    session: &OutsideSession,
    chat: Option<&ResumePoint>,
    history: History,
    at: i64,
    place: Place,
) -> Result<String, ChatError> {
    let chat_id = match chat {
        Some(chat) => chat.chat.id.clone(),
        None => random::uuid()?,
    };
    let segment_id = random::uuid()?;
    let next = NextPositions {
        thread: chat.map_or(1, |chat| chat.next.thread),
        turn: 1,
    };
    let start = HistoryPlace::default();
    let mut reader = history_reader(session, &chat_id, &segment_id, next, start);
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
    let mut segment_fields = json!({
        "chat_id": chat_id,
        "position": chat.map_or(1, |chat| chat.segment.position + 1),
        "agent": session.agent,
        "session_id": session.session_id,
        "source": history.source,
        "read_cursor": history.cursor,
        "read_short": place == Place::Instead && reader.starts_part_way(),
        "messages_only": history.messages_only,
        "next_line": reader.next_line(),
        "started_at": at,
    });
    if let Some(chat) = chat.filter(|_| place == Place::After) {
        // It is the same session, so its agent still knows what it was told.
        segment_fields["introduction"] = json!(chat.segment.introduction);
    }
    let read_at = history.updated_at.unwrap_or(session.updated_at);
    let mut seen = json!({
        "chat_id": chat_id,
        "updated_at": session.updated_at,
        "updated_when_read": read_at,
    });
    if history.source == SegmentSource::Load {
        seen["updated_after_load"] = json!(read_at);
    }
    let old = chat.map(|chat| chat.segment.id.clone());
    let history = NewHistory {
        chat: patch(Table::Chat, &chat_id, chat_fields),
        segment: patch(Table::Segment, &segment_id, segment_fields),
        session: patch(Table::OutsideSession, &session.id, seen),
        replaces: old.filter(|_| place == Place::Instead),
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
    let has_history: Filter =
        Box::new(|message| message["params"]["update"]["sessionUpdate"] != "cursor_update");
    let answered = lease
        .ask_and_keep("_session/read", params, Some(has_history))
        .await?;
    let (updates, reply) = opened(services, lease, session, answered).await?;
    Ok(History {
        updates,
        source: SegmentSource::Read,
        cursor: reply["cursorId"].as_str().map(str::to_string),
        updated_at: None,
        messages_only: false,
    })
}

/// Opens the session for its history, and gives the time that the agent has for it then. What another program added
/// meanwhile would count as read, so the session is then loaded again.
///
/// Antigravity moves the time of a session by itself when it is first loaded, to a time just after its last turn. That is
/// before the load began, and a change that another program made is not.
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
    let mut before = listed_time(lease, session).await?;
    let mut loads = 0;
    let (updates, updated_at) = loop {
        let began_at = clock::now_milliseconds() - CLOCK_JUMP_MILLISECONDS;
        let updates = load_once(services, lease, session).await?;
        loads += 1;
        let after = listed_time(lease, session).await?;
        let has_changed = after != before && after.is_some_and(|after| after >= began_at);
        if !has_changed || loads == MOST_LOADS {
            break (updates, after);
        }
        before = after;
    };
    Ok(History {
        updates,
        source: SegmentSource::Load,
        cursor: None,
        updated_at,
        messages_only: false,
    })
}

/// Opens the session, which makes the agent send its history, and closes it again.
async fn load_once(
    services: &Services,
    lease: &mut Lease,
    session: &OutsideSession,
) -> Result<Vec<String>, ChatError> {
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
    Ok(updates)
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
