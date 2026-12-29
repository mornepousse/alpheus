//! The Tools menu: built-in and user entries behind `alpheus-launch --tools`. The pure half, a module of the launcher; the glue is `features::tools`.
//!
//! See: docs/features/tools-menu.md.

pub mod binds;
pub mod catalog;
pub mod diag;
pub mod nav;
pub mod panel;
pub mod read;

// What the daemon's other features name, through the role (its own feature, `features/tools`, names the files):
// the launcher's surface runs a `ToolAction`, the startup hands the reader's `Counts` and `StateJob` to the loop.
pub use nav::counts::Counts;
pub use nav::state_job::StateJob;
pub use nav::tool_action::ToolAction;
