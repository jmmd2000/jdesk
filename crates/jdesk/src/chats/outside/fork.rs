//! Goes on with a chat from outside, in its own session or in a copy of it.

use jdesk_core::record::{OutsideSession, Table};
use jdesk_store::ResumePoint;
use serde_json::{Value, json};

use super::super::error::ChatError;
use super::super::{Services, patch};
use crate::clock;
use crate::random;

/// Adds the part of the chat that jdesk runs in the session itself. The chat's agent resumes it with the next prompt.
pub async fn go_on(
    services: &Services,
    chat: &ResumePoint,
    session: &OutsideSession,
) -> Result<(), ChatError> {
    let start = json!({
        "session_id": session.session_id,
        // What other programs add is read from here on, with jdesk's own turns among it.
        "read_cursor": chat.segment.read_cursor,
        "introduction": chat.segment.introduction,
    });
    add_segment(
        services,
        chat,
        session,
        start,
        json!({ "last_error": null }),
    )
    .await
}

/// Adds the part of the chat that runs in a copy. The chat's agent makes the copy when it starts, with the next prompt.
pub async fn fork(
    services: &Services,
    chat: &ResumePoint,
    session: &OutsideSession,
) -> Result<(), ChatError> {
    let mode = services
        .agent(session.agent)
        .await?
        .ask_first_mode()
        .to_string();
    let start = json!({
        "fork_of": session.session_id,
        // The copy has what the session was told.
        "introduction": chat.segment.introduction,
    });
    let options = json!({
        "mode": mode,
        "last_error": null,
        "last_activity_at": clock::now_milliseconds(),
    });
    add_segment(services, chat, session, start, options).await
}

async fn add_segment(
    services: &Services,
    chat: &ResumePoint,
    session: &OutsideSession,
    start: Value,
    chat_fields: Value,
) -> Result<(), ChatError> {
    let now = clock::now_milliseconds();
    let mut new_segment = patch(Table::Segment, &random::uuid()?, start);
    let fields = json!({
        "chat_id": chat.chat.id,
        "position": chat.segment.position + 1,
        "agent": session.agent,
        "source": "live",
        "started_at": now,
    });
    let fields = patch(Table::Segment, &new_segment.id, fields).fields;
    new_segment.fields.extend(fields);
    // The chat keeps itself in step from now on, or goes its own way. A newer copy is no news for it either way.
    let left_behind = json!({ "updated_after_load": null });
    let rows = vec![
        patch(Table::Segment, &chat.segment.id, json!({ "ended_at": now })),
        new_segment,
        patch(Table::Chat, &chat.chat.id, chat_fields),
        patch(Table::OutsideSession, &session.id, left_behind),
    ];
    services.writer.write(rows).await?;
    Ok(())
}
