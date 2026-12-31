//! Which chats the user is looking at.

use std::collections::{BTreeSet, HashMap};
use std::sync::{Arc, Mutex, PoisonError};

#[derive(Default)]
pub struct Screens {
    shown: Mutex<Shown>,
}

#[derive(Default)]
struct Shown {
    last_number: u64,
    chats: HashMap<u64, String>,
}

/// One window that shows a chat and has the focus. The chat counts as on screen until this is dropped.
pub struct OnScreen {
    screens: Arc<Screens>,
    number: u64,
}

impl Screens {
    pub fn show(self: &Arc<Self>, chat_id: String) -> OnScreen {
        let mut shown = self.shown.lock().unwrap_or_else(PoisonError::into_inner);
        shown.last_number += 1;
        let number = shown.last_number;
        shown.chats.insert(number, chat_id);
        OnScreen {
            screens: Arc::clone(self),
            number,
        }
    }

    pub fn chats(&self) -> BTreeSet<String> {
        let shown = self.shown.lock().unwrap_or_else(PoisonError::into_inner);
        shown.chats.values().cloned().collect()
    }
}

impl Drop for OnScreen {
    fn drop(&mut self) {
        let mut shown = self
            .screens
            .shown
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        shown.chats.remove(&self.number);
    }
}
