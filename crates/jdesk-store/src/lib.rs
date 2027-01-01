//! The record on disk: the database, content files, traces and backups.

mod artefacts;
mod backup;
mod backup_content;
mod backup_folder;
#[cfg(test)]
mod backup_size;
mod children;
mod content;
mod database;
mod delete;
mod diff;
mod error;
mod folder_trust;
mod folders;
mod growing;
mod offers;
mod outside;
mod project_summary;
mod projects;
mod read;
#[cfg(test)]
mod read_cost;
mod rebuild;
mod record_writer;
mod search;
mod server_images;
mod settings;
mod shared_servers;
mod sizes;
mod stop;
mod tables;
#[cfg(test)]
mod testing;
mod trace;
mod usage;
mod write;

pub use artefacts::{FoundFile, NewIDs};
pub use backup::{DailyBackup, copy_before_update, is_daily_copy, run_daily_backup};
pub use backup_content::is_backup_content;
pub use content::ContentStore;
pub use database::{Database, MetaKey};
pub use error::StoreError;
pub use folders::{DataFolder, Tier};
pub use outside::{HistoryCopy, KnownSessions, NewHistory};
pub use project_summary::ProjectChat;
pub use projects::Repo;
pub use read::{ListPlace, OpenRequest, Reader, ResumePoint, StoredOffer, SummaryInput, TableSize};
pub use rebuild::{RebuildSource, RebuiltChat};
pub use record_writer::{Applied, RecordWriter};
pub use search::SearchScope;
pub use sizes::{folder_bytes, free_bytes};
pub use stop::StopSign;
pub use time::Date;
pub use trace::{Direction, StoredLine, Trace, TraceFiles, TraceLine, mark_trace_lost};
pub use write::{LARGEST_WRITE, Written};
