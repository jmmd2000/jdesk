//! A line an agent sent, and the requests that wait for a reply from it.

use std::collections::HashMap;

use serde::{Deserialize, Serialize};
use serde_json::Value;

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

/// The method of each request sent to the agent that has no reply yet. A reply names only the request's ID.
#[derive(Debug, Default)]
pub struct SentRequests {
    methods: HashMap<String, String>,
}

impl SentRequests {
    /// Takes note of a line sent to the agent. A line that is not a request changes nothing.
    pub fn note_sent(&mut self, text: &str) {
        let message: Value = serde_json::from_str(text).unwrap_or(Value::Null);
        if let (Some(id), Some(method)) = (message.get("id"), message["method"].as_str()) {
            self.methods.insert(id.to_string(), method.to_string());
        }
    }

    /// Forgets the request that a line from the agent replies to.
    pub fn note_reply(&mut self, line: &RawLine) {
        if line.message.get("method").is_none()
            && let Some(id) = line.message.get("id")
        {
            self.methods.remove(&id.to_string());
        }
    }

    pub fn method(&self, id: &Value) -> Option<&str> {
        self.methods.get(&id.to_string()).map(String::as_str)
    }
}
