//! Keeps a chat in step with a session that other programs write, while the chat is on screen.

use std::sync::Arc;
use std::time::Duration;

use tokio::sync::oneshot;

use super::super::{Chats, Reason};

const READ_EVERY: Duration = Duration::from_secs(2);

/// Dropping it ends the reads.
pub struct Following {
    _keep: oneshot::Sender<()>,
}

/// Looks for what is new in the session at once, and then every two seconds if the agent can give that without opening the
/// session. A chat that can't be followed is left as it is.
pub fn follow(chats: Arc<Chats>, chat_id: String) -> Following {
    let (keep, mut dropped) = oneshot::channel();
    tokio::spawn(async move {
        let mut has_failed = false;
        let mut is_first_look = true;
        loop {
            // The user has just opened the chat, so the first look is not one that the helper makes on its own.
            let reason = (!is_first_look).then_some(Reason::OutsideChats);
            is_first_look = false;
            match chats.bring_in(&chat_id, false, reason).await {
                Ok(()) => has_failed = false,
                Err(error) if !has_failed => {
                    has_failed = true;
                    let log = &chats.services.log;
                    log.trouble(&format!("could not follow chat {chat_id}"), &error);
                }
                Err(_) => {}
            }
            if !chats.can_follow(&chat_id).await {
                return;
            }
            // A read is never cut off, because the agent's answer to it would be taken for that to the next one.
            if tokio::time::timeout(READ_EVERY, &mut dropped).await.is_ok() {
                return;
            }
        }
    });
    Following { _keep: keep }
}
