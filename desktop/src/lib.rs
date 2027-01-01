//! The parts of the window that don't need a window: finding the helper, reading its address, what each
//! link does, and the number on the taskbar icon.

mod address;
mod computer;
mod connect;
mod count;
mod links;
pub mod log;
mod place;
mod problem;

pub use address::StartAddress;
pub use computer::{Computer, Output, RunError, Session, Windows};
pub use connect::connect;
pub use count::waiting_count;
pub use links::{Destination, destination, is_interface};
pub use place::Place;
pub use problem::Problem;
