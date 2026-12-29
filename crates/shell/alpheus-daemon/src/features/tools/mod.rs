//! The Tools menu's glue: built-in and user entries behind the launcher's tools mode. The pure half is
//! `alpheus_launcher::tools`; `app/` and `join.rs` are the glue, in this folder.
//!
//! See: docs/features/tools-menu.md.

mod app;
mod join;

pub use app::commands::{Commands, builtin_argv};
pub(crate) use app::{ToolsApp, binds_disk::binds_refusal};
pub(crate) use join::clipboard_state;
