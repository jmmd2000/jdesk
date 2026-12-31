//! The record on disk: the database, content files, traces and backups.

mod backup;
mod database;
mod error;
mod folders;

pub use backup::run_daily_backup;
pub use database::{Database, MetaKey, TableSize};
pub use error::StoreError;
pub use folders::{DataFolder, Tier};
pub use time::Date;
