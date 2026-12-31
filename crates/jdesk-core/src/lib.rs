//! The chat logic that needs no files, no network and no clock of its own.

pub mod adapter;
pub mod agent;
pub mod alert;
pub mod antigravity;
pub mod api;
pub mod artefact;
pub mod attachment;
pub mod change;
pub mod chat;
pub mod claude;
pub mod codex;
pub mod handover;
pub mod introduction;
pub mod known;
pub mod line;
pub mod mcp_server;
pub mod mcp_use;
pub mod options;
pub mod outside;
pub mod own_server;
pub mod project;
pub mod project_summary;
pub mod quota;
pub mod record;
pub mod recorder;
pub mod replay;
pub mod secrets;
pub mod settings;
pub mod setup;
pub mod standing_question;
mod subagents;
pub mod summary;
#[cfg(test)]
mod testing;
pub mod translate;
pub mod trust;
