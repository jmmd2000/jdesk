//! Goes on with a chat from outside in a copy of its session, so that two programs never write one session.

use std::path::Path;

use jdesk_core::record::{OutsideSession, SegmentSource, Table};
use jdesk_store::ResumePoint;
use serde_json::json;

use super::super::error::ChatError;
use super::super::{Services, patch};
use super::read::catch_up;
use super::seat::Urgency;
use crate::clock;
use crate::random;

/// Makes a segment for the copy. The chat's own agent makes the copy itself when it starts, with the next prompt.
pub async fn fork(services: &Services, chat_id: &str) -> Result<(), ChatError> {
    let (chat, session) = find(services, chat_id).await?;
    let agent = services.agent(session.agent)?;
    let folder = Path::new(&chat.chat.folder);
    if !folder.is_dir() {
        return Err(ChatError::FolderMissing(folder.to_path_buf()));
    }
    let mode = agent.ask_first_mode().to_string();
    if !services.trust.allows(agent, folder).await? {
        return Err(ChatError::FolderNotTrusted);
    }

    let seat = services.outside.seat(session.agent);
    // The copy has everything up to now, so the chat has to have it too. Nothing else reads the session until the new
    // segment is there.
    if chat.segment.source == SegmentSource::Read {
        let lease = seat.take(services, Urgency::UserWaits).await?;
        let mut lease = lease.ok_or(ChatError::Stopping)?;
        let (chat, session) = find(services, chat_id).await?;
        let now = clock::now_milliseconds();
        catch_up(services, &mut lease, &session, &chat.segment, now).await?;
        add_segment(services, &chat, &session, &mode).await
    } else {
        let _held = seat.hold().await;
        let (chat, session) = find(services, chat_id).await?;
        add_segment(services, &chat, &session, &mode).await
    }
}

/// Fails for a chat that jdesk runs, and for one that takes no prompt.
async fn find(
    services: &Services,
    chat_id: &str,
) -> Result<(ResumePoint, OutsideSession), ChatError> {
    let id = chat_id.to_string();
    let find = services
        .readers
        .read(move |reader| Ok((reader.resume_point(&id)?, reader.session_of_chat(&id)?)));
    let (chat, session) = find.await?;
    let chat = chat.ok_or(ChatError::UnknownChat)?;
    if chat.chat.archived_at.is_some() {
        return Err(ChatError::Archived);
    }
    match session {
        Some(session) if chat.segment.source != SegmentSource::Live => Ok((chat, session)),
        _ => Err(ChatError::Own),
    }
}

async fn add_segment(
    services: &Services,
    chat: &ResumePoint,
    session: &OutsideSession,
    mode: &str,
) -> Result<(), ChatError> {
    let now = clock::now_milliseconds();
    let new_segment = json!({
        "chat_id": chat.chat.id,
        "position": chat.segment.position + 1,
        "agent": session.agent,
        "source": "live",
        "fork_of": session.session_id,
        "started_at": now,
    });
    let options = json!({ "mode": mode, "last_error": null, "last_activity_at": now });
    // The chat goes its own way now, so a newer copy of the session is no news for it.
    let left_behind = json!({ "updated_after_load": null });
    let rows = vec![
        patch(Table::Segment, &chat.segment.id, json!({ "ended_at": now })),
        patch(Table::Segment, &random::uuid()?, new_segment),
        patch(Table::Chat, &chat.chat.id, options),
        patch(Table::OutsideSession, &session.id, left_behind),
    ];
    services.writer.write(rows).await?;
    Ok(())
}
