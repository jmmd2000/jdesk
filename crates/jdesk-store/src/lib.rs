//! The record on disk: the database, content files, traces and backups.

mod error;
mod folders;

pub use error::StoreError;
pub use folders::{DataFolder, Tier};
