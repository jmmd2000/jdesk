//! The requests an agent sent that wait for an answer.

use std::collections::HashMap;
use std::sync::{Mutex, MutexGuard, PoisonError};

use serde_json::Value;
use tokio::sync::oneshot;

/// Joins the two sides of a request: the chat, which gives the answer, and the connection, which sends it.
/// Either may come first.
#[derive(Default)]
pub struct Answers {
    waiting: Mutex<HashMap<String, Waiting>>,
}

struct Waiting {
    sender: Option<oneshot::Sender<Value>>,
    receiver: Option<oneshot::Receiver<Value>>,
}

impl Answers {
    /// Takes note of a request. Call it before either side is told of the request.
    pub fn expect(&self, request_id: &Value) {
        let (sender, receiver) = oneshot::channel();
        let waiting = Waiting {
            sender: Some(sender),
            receiver: Some(receiver),
        };
        self.lock().insert(request_id.to_string(), waiting);
    }

    /// What the answer will arrive on. `None` for a request that nobody will answer.
    pub fn receiver(&self, request_id: &Value) -> Option<oneshot::Receiver<Value>> {
        self.lock()
            .get_mut(&request_id.to_string())?
            .receiver
            .take()
    }

    pub fn give(&self, request_id: &Value, result: Value) {
        let waiting = self
            .lock()
            .get_mut(&request_id.to_string())
            .and_then(|waiting| waiting.sender.take());
        if let Some(sender) = waiting {
            // Fails only when the connection has closed.
            let _ = sender.send(result);
        }
    }

    pub fn forget(&self, request_id: &Value) {
        self.lock().remove(&request_id.to_string());
    }

    fn lock(&self) -> MutexGuard<'_, HashMap<String, Waiting>> {
        self.waiting.lock().unwrap_or_else(PoisonError::into_inner)
    }
}
