//! A line an agent sent, and the requests that wait for a reply from it.

use std::collections::HashMap;

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::record::Table;

/// Where a line sits in its segment. Row IDs are built from it, so the same lines always give the same rows.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LinePlace {
    pub segment_id: String,
    pub number: i64,
}

impl LinePlace {
    /// The ID of the row that this line makes in `table`. A line makes at most one row in each table.
    pub fn row_id(&self, table: Table) -> String {
        format!("{}-{}-{}", self.segment_id, self.number, table.name())
    }
}

/// One line from the agent, as JSON.
#[derive(Debug, Clone, PartialEq)]
pub struct RawLine {
    pub place: LinePlace,
    pub message: Value,
}

impl RawLine {
    /// Text that is not JSON becomes `null`, which says nothing.
    pub fn new(place: LinePlace, text: &str) -> RawLine {
        RawLine {
            place,
            message: serde_json::from_str(text).unwrap_or(Value::Null),
        }
    }
}

/// The requests sent to the agent that have no reply yet, by ID. A reply names only the request's ID.
#[derive(Debug, Default)]
pub struct SentRequests {
    requests: HashMap<String, SentRequest>,
}

#[derive(Debug)]
struct SentRequest {
    method: String,
    prompt_id: Option<String>,
}

/// Names the prompt that a request carries, so that its reply can be told from others, also in a trace.
pub fn name_prompt(params: &mut Value, prompt_id: &str) {
    params["_meta"]["jdesk"] = json!({ "promptId": prompt_id });
}

impl SentRequests {
    /// Takes note of a line sent to the agent. A line that is not a request changes nothing.
    pub fn note_sent(&mut self, text: &str) {
        let message: Value = serde_json::from_str(text).unwrap_or(Value::Null);
        if let (Some(id), Some(method)) = (message.get("id"), message["method"].as_str()) {
            let prompt_id = message["params"]["_meta"]["jdesk"]["promptId"].as_str();
            let request = SentRequest {
                method: method.to_string(),
                prompt_id: prompt_id.map(str::to_string),
            };
            self.requests.insert(id.to_string(), request);
        }
    }

    /// Forgets the request that a line from the agent replies to.
    pub fn note_reply(&mut self, line: &RawLine) {
        if line.message.get("method").is_none()
            && let Some(id) = line.message.get("id")
        {
            self.requests.remove(&id.to_string());
        }
    }

    pub fn method(&self, id: &Value) -> Option<&str> {
        let request = self.requests.get(&id.to_string())?;
        Some(&request.method)
    }

    /// The prompt that `name_prompt` named in the request.
    pub fn prompt_id(&self, id: &Value) -> Option<&str> {
        self.requests.get(&id.to_string())?.prompt_id.as_deref()
    }
}
