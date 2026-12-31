//! The record on disk: the database, content files, traces and backups.

mod backup;
mod database;
mod error;
mod folders;
mod read;
mod sizes;
mod tables;
#[cfg(test)]
mod testing;
mod trace;
mod write;

pub use backup::run_daily_backup;
pub use database::{Database, MetaKey};
pub use error::StoreError;
pub use folders::{DataFolder, Tier};
pub use read::{Reader, ResumePoint, TableSize};
pub use sizes::{folder_bytes, free_bytes};
pub use time::Date;
pub use trace::{Direction, StoredLine, Trace, TraceFiles, TraceLine, mark_trace_lost};
pub use write::{LARGEST_WRITE, Written};
