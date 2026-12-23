//! The Tools menu: built-in and user entries behind `alpheus-launch --tools`. The pure half, a module of the launcher; the glue is `features::tools`.
//!
//! See: docs/features/tools-menu.md.

pub mod binds;
pub mod catalog;
pub(crate) use alpheus_config::tools as config;
pub mod diag;
pub mod nav;
pub mod panel;
pub mod read;

#[cfg(test)]
pub use binds::Bind;
pub use binds::{Binds, group_hits};
#[cfg(test)]
pub use catalog::Program;
pub use catalog::{BUILTINS, BuiltinAction, Catalog, Context};
pub use catalog::{Choices, Clip, Entry, EntryKind, FOLDER};
pub use config::BuiltinCommands;
pub use config::{CHOICE_PLACEHOLDER, EntryConfig, TEXT_PLACEHOLDER};
pub use diag::Subnet;
pub use nav::{Counts, Job, Level, RowId, StateJob, Step, ToolAction, ToolRow, ToolsState, Trail};
#[cfg(test)]
pub use panel::ITEM_GAP;
pub use panel::{
    Action, HEAD_LIFT, Label, Panel, PanelRow, RECENT_MAX, Tab, actions, pane_eighths, panel_page, recent_entries, window, window_of,
};
