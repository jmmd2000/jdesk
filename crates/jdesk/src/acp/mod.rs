//! One connection to one agent process.
//!
//! The helper reads and writes the process's lines itself. Each goes to the trace first, then to the chat as events.
//! The `agent-client-protocol` crate gets the same lines, and gives each request its ID and its reply. It passes on
//! only what it has a type for, so nothing that is recorded comes from it.

mod answers;
mod connection;
mod greeting;
mod line_log;
mod pages;
mod process;
mod session;
mod side;

pub use self::connection::Connection;
pub use self::greeting::{AgentError, error_value, refused, shows_sign_in};
pub use self::line_log::LineLog;
pub use self::pages::Pages;
pub use self::session::{FromAgent, RunningAgent, Start, start};
pub use self::side::{Filter, SideAgent, SideStart};
