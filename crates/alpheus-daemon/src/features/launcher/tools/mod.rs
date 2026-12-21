//! The Tools menu: built-in and user entries behind `alpheus-launch --tools`. Pure parts here; the glue is `app.rs`, in this folder.
//!
//! See: docs/features/tools-menu.md.

mod app;
mod binds;
mod catalog;
mod config;
mod diag;
mod join;
mod nav;
mod panel;
mod read;

pub(crate) use app::binds_refusal;
pub use app::{Commands, ToolsApp, builtin_argv};
pub use binds::{Bind, Binds, group_hits};
pub use catalog::{BUILTINS, BuiltinAction, Catalog, Choices, Clip, Context, Entry, EntryKind, FOLDER, Program};
pub use config::{BuiltinCommands, CHOICE_MAX, CHOICE_PLACEHOLDER, EntryConfig, TEXT_PLACEHOLDER, TOOL_NAME_MAX, ToolsConfig};
pub use config::{bounded as tools_bounded, number as tools_number, validate as tools_validate};
pub use diag::Subnet;
pub use join::clipboard_state;
pub use nav::{Counts, Job, Level, RowId, StateJob, Step, ToolAction, ToolRow, ToolsState, Trail};
pub use panel::{
    Action, HEAD_LIFT, ITEM_GAP, Label, Panel, PanelRow, RECENT_MAX, Tab, actions, pane_eighths, panel_page, recent_entries, window,
    window_of,
};
