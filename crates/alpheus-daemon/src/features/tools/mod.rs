//! The Tools menu: built-in and user entries behind `alpheus-launch --tools`. Pure parts here; the glue is `app/mod.rs`, in this folder.
//!
//! See: docs/features/tools-menu.md.

mod app;
mod binds;
mod catalog;
pub(crate) use alpheus_config::tools as config;
mod diag;
mod join;
mod nav;
mod panel;
mod read;

pub use app::{Commands, builtin_argv};
pub(crate) use app::{ToolsApp, binds_refusal};
#[cfg(test)]
pub(crate) use binds::Bind;
pub(crate) use binds::{Binds, group_hits};
#[cfg(test)]
pub(crate) use catalog::Program;
pub use catalog::{BUILTINS, BuiltinAction, Catalog, Context};
pub(crate) use catalog::{Choices, Clip, Entry, EntryKind, FOLDER};
pub use config::BuiltinCommands;
pub(crate) use config::{CHOICE_MAX, CHOICE_PLACEHOLDER, EntryConfig, TEXT_PLACEHOLDER, TOOL_NAME_MAX};
pub use diag::Subnet;
pub(crate) use join::clipboard_state;
pub(crate) use nav::{Counts, Job, Level, RowId, StateJob, Step, ToolAction, ToolRow, ToolsState, Trail};
#[cfg(test)]
pub(crate) use panel::ITEM_GAP;
pub(crate) use panel::{
    Action, HEAD_LIFT, Label, Panel, PanelRow, RECENT_MAX, Tab, actions, pane_eighths, panel_page, recent_entries, window, window_of,
};
