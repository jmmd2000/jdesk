//! One connection to one agent process.
//!
//! The helper reads and writes the process's lines itself. Each goes to the trace first, then to the chat as events.
//! The `agent-client-protocol` crate gets the same lines, and gives each request its ID and its reply. It passes on
//! only what it has a type for, so nothing that is recorded comes from it.

mod answers;
mod connection;
mod line_log;
mod pages;
mod process;
mod session;

pub use self::connection::Connection;
pub use self::line_log::LineLog;
pub use self::process::AgentProcess;
pub use self::session::{FromAgent, Start, start};
