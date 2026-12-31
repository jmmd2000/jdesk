//! Keeps a chat in step with a session that another program writes, while the chat is on screen.

use std::sync::Arc;
use std::time::Duration;

use jdesk_core::record::SegmentSource;
use tokio::sync::oneshot;

use super::super::Services;
use super::super::error::ChatError;
use super::read::catch_up;
use super::seat::Urgency;
use crate::clock;

const READ_EVERY: Duration = Duration::from_secs(2);

/// Dropping it ends the reads.
pub struct Following {
    _keep: oneshot::Sender<()>,
}

/// Reads what is new in the session every two seconds. A chat that can't be followed is left as it is.
pub fn follow(services: &Arc<Services>, chat_id: String) -> Following {
    let (keep, mut dropped) = oneshot::channel();
    let services = Arc::clone(services);
    tokio::spawn(async move {
        let mut has_failed = false;
        loop {
            match read_once(&services, &chat_id).await {
                Ok(true) => has_failed = false,
                Ok(false) => return,
                Err(error) if !has_failed => {
                    has_failed = true;
                    let log = &services.log;
                    log.warn(&format!("could not follow chat {chat_id}: {error}"));
                }
                Err(_) => {}
            }
            // A read is never cut off, because the agent's answer to it would be taken for that to the next one.
            if tokio::time::timeout(READ_EVERY, &mut dropped).await.is_ok() {
                return;
            }
        }
    });
    Following { _keep: keep }
}

/// Gives false for a chat that has nothing to follow.
async fn read_once(services: &Services, chat_id: &str) -> Result<bool, ChatError> {
    if services.places.is_closed() {
        return Ok(false);
    }
    let id = chat_id.to_string();
    let find = move |reader: &mut jdesk_store::Reader| {
        Ok((reader.resume_point(&id)?, reader.session_of_chat(&id)?))
    };
    let (Some(chat), Some(session)) = services.readers.read(find.clone()).await? else {
        return Ok(false);
    };
    if chat.segment.source != SegmentSource::Read {
        return Ok(false);
    }
    let seat = services.outside.seat(session.agent);
    let Some(mut lease) = seat.take(services, Urgency::Background).await? else {
        return Ok(true);
    };
    // Another read may have moved the cursor while this one waited for the agent.
    let (Some(chat), Some(session)) = services.readers.read(find).await? else {
        return Ok(false);
    };
    if chat.segment.source != SegmentSource::Read {
        return Ok(false);
    }
    let now = clock::now_milliseconds();
    catch_up(services, &mut lease, &session, &chat.segment, now).await?;
    Ok(true)
}
