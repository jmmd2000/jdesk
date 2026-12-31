//! Puts every line that passes between the helper and an agent in the trace, and gives the events in it.

use std::borrow::Cow;
use std::sync::{Mutex, MutexGuard, PoisonError};

use jdesk_core::agent::{Agent, read_line};
use jdesk_core::chat::{Clocks, Event};
use jdesk_core::line::{LinePlace, RawLine, SentRequests};
use jdesk_core::mcp_server::without_server_details;
use jdesk_core::replay::OwnEvent;
use jdesk_core::secrets::KnownSecrets;
use jdesk_store::{Direction, Trace, TraceLine};

use crate::clock;

/// The trace of the segment that a chat is in now. The tasks that read and write the agent's lines share it.
/// Adding a line is a short write to a file, so it is done on the async thread.
///
/// No line reaches the trace with a token of an MCP server in it: a line that hands servers over keeps only their names,
/// and the text of each known secret is hidden in every line.
pub struct LineLog {
    secrets: KnownSecrets,
    open: Mutex<Option<OpenSegment>>,
}

struct OpenSegment {
    id: String,
    trace: Trace,
    sent: SentRequests,
    /// Set when a line has not reached the trace.
    has_gap: bool,
}

impl LineLog {
    /// `secrets` are the tokens that the agent may know.
    pub fn new(segment_id: String, trace: Trace, secrets: KnownSecrets) -> LineLog {
        LineLog {
            secrets,
            open: Mutex::new(Some(OpenSegment {
                id: segment_id,
                trace,
                sent: SentRequests::default(),
                has_gap: false,
            })),
        }
    }

    /// A line of the agent with the known secrets hidden. Everything that comes from the agent goes through it before it is
    /// used, so that no row and no error can have one either.
    pub fn hide<'a>(&self, text: &'a str) -> Cow<'a, str> {
        self.secrets.hide(text)
    }

    /// Takes a line that has been through `hide`. Gives the events in it, which happened at the time that the trace has for
    /// it.
    pub fn heard(&self, text: &str, at: Clocks, agent: &dyn Agent, process: u32) -> Vec<Event> {
        let mut open = self.lock();
        let Some(segment) = open.as_mut() else {
            return Vec::new();
        };
        let place = LinePlace {
            segment_id: segment.id.clone(),
            number: segment.add(Direction::FromAgent, text, at),
        };
        let line = RawLine::new(place, text);
        read_line(agent, &line, &mut segment.sent, process)
    }

    /// Call it before the line is sent, so that no reply comes to a request that is not known yet.
    pub fn sent(&self, text: &str) {
        if let Some(segment) = self.lock().as_mut() {
            segment.sent.note_sent(text);
            let text = without_server_details(text);
            segment.add(Direction::ToAgent, &self.secrets.hide(&text), clock::now());
        }
    }

    /// Adds a line of the agent's error output.
    pub fn note_error(&self, text: &str) {
        if let Some(segment) = self.lock().as_mut() {
            segment.add(Direction::Stderr, &self.secrets.hide(text), clock::now());
        }
    }

    /// Adds an event of the helper's own.
    pub fn note_event(&self, event: &OwnEvent, at: Clocks) {
        let mut open = self.lock();
        let Some(segment) = open.as_mut() else {
            return;
        };
        match serde_json::to_string(event) {
            Ok(text) => {
                segment.add(Direction::Helper, &self.secrets.hide(&text), at);
            }
            Err(_) => segment.has_gap = true,
        }
    }

    pub fn set_adapter(&self, adapter: String) {
        if let Some(segment) = self.lock().as_mut() {
            segment.trace.set_adapter(adapter);
        }
    }

    /// Goes on in a new segment. Gives the number that the next line of the old one would have had.
    pub fn move_to(&self, segment_id: String, trace: Trace) -> Option<i64> {
        let mut open = self.lock();
        let segment = open.as_mut()?;
        let next_line = segment.trace.next_line();
        segment.id = segment_id;
        segment.trace = trace;
        Some(next_line)
    }

    /// Call it when lines of the agent will not be added.
    pub fn note_gap(&self) {
        if let Some(segment) = self.lock().as_mut() {
            segment.has_gap = true;
        }
    }

    /// False once a line is missing from the trace.
    pub fn is_whole(&self) -> bool {
        self.lock()
            .as_ref()
            .is_none_or(|segment| !segment.has_gap && segment.trace.is_whole())
    }

    /// Closes the trace. A line that comes later is lost. Gives the segment's ID and the number its next line gets.
    pub fn close(&self) -> Option<(String, i64)> {
        let segment = self.lock().take()?;
        Some((segment.id, segment.trace.next_line()))
    }

    fn lock(&self) -> MutexGuard<'_, Option<OpenSegment>> {
        self.open.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl OpenSegment {
    /// A line that can't be written still gets a number. `is_whole` then says that the trace has a gap.
    fn add(&mut self, direction: Direction, text: &str, at: Clocks) -> i64 {
        let line = TraceLine {
            at,
            direction,
            text,
        };
        self.trace.append(line).0
    }
}
