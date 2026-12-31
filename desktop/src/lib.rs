//! The parts of the window that don't need a window: finding the helper, reading its address, and what each link does.

mod address;
mod computer;
mod connect;
mod links;
mod problem;

pub use address::StartAddress;
pub use computer::{Computer, Output, RunError, Windows};
pub use connect::connect;
pub use links::{Destination, destination};
pub use problem::Problem;
