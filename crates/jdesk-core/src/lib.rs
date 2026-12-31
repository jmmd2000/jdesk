//! The chat logic that needs no files, no network and no clock of its own.

mod adapter;
pub mod agent;
pub mod antigravity;
pub mod api;
pub mod change;
pub mod chat;
pub mod claude;
pub mod codex;
pub mod line;
pub mod quota;
pub mod record;
pub mod recorder;
mod subagents;
#[cfg(test)]
mod testing;
pub mod translate;
