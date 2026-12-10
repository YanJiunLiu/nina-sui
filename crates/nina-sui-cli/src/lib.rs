pub mod cli;
pub mod core;
pub mod integrations;
pub mod modules;
pub mod server;

// Symmetric flat re-exports so internal `crate::*` paths and integration tests stay concise.
pub use core::{ai_history, fs_browser, remote_sources, settings, static_store, vault};
pub use integrations::{
    antigravity, gdrive_sync, google_auth, hooks_installer, mcp, token_quota, wiki_hub,
};
pub use modules::{calendar, code_flow, custom_tabs, gcal, gitlab, jira, pikmin};
