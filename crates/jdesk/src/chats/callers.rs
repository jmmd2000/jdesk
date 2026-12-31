//! The tokens with which the agents of chats call jdesk's own MCP server. Each names one chat, for as long as one process
//! of its agent runs.
//!
//! Only a hash of a token is kept, as with those of a sign-in.

use std::collections::HashMap;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use sha2::{Digest, Sha256};

use crate::error::HelperError;
use crate::random;

#[derive(Clone, Default)]
pub struct Callers {
    /// The ID of the chat, by the hash of its token.
    chats: Arc<Mutex<HashMap<String, String>>>,
}

/// Keeps a token good until it is dropped.
pub struct CallerPass {
    callers: Callers,
    hash: String,
}

impl Drop for CallerPass {
    fn drop(&mut self) {
        self.callers.lock().remove(&self.hash);
    }
}

impl Callers {
    /// Makes a token for a chat. Gives it with what keeps it good.
    pub fn admit(&self, chat_id: &str) -> Result<(String, CallerPass), HelperError> {
        let token = random::token()?;
        let hash = hash(&token);
        self.lock().insert(hash.clone(), chat_id.to_string());
        let callers = self.clone();
        Ok((token, CallerPass { callers, hash }))
    }

    /// The chat that a token names.
    pub fn chat_of(&self, token: &str) -> Option<String> {
        self.lock().get(&hash(token)).cloned()
    }

    fn lock(&self) -> MutexGuard<'_, HashMap<String, String>> {
        self.chats.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

fn hash(token: &str) -> String {
    random::hexadecimal(&Sha256::digest(token.as_bytes()))
}
