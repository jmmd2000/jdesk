//! The extension with which the adapters for Claude and Codex take a message into a turn that runs.

use serde_json::{Value, json};

use crate::agent::Translated;
use crate::line::{RawLine, SentRequests};

const METHOD: &str = "_session/steering";

/// Whether the agent's reply to `initialize` says that it has the extension.
pub fn is_offered(initialized: &Value) -> bool {
    initialized["_meta"]["steering"]["supported"] == true
}

/// The request that hands the message over, as its method and its params.
pub fn request(session_id: &str, content: Vec<Value>) -> (&'static str, Value) {
    let params = json!({
        "sessionId": session_id,
        "prompt": content,
        // Without it, an agent whose turn has just ended would start one that the chat knows nothing of.
        "_meta": { "steering": { "idleBehavior": "promptRequired" } },
    });
    (METHOD, params)
}

/// What the agent said to such a request. `None` for any other line.
pub fn answer(line: &RawLine, sent: &SentRequests) -> Option<Translated> {
    if line.message.get("method").is_some() {
        return None;
    }
    let id = line.message.get("id")?;
    if sent.method(id)? != METHOD {
        return None;
    }
    Some(Translated::MessageAnswered {
        prompt_id: sent.prompt_id(id)?.to_string(),
        is_accepted: line.message["result"]["outcome"] == "injected",
    })
}
