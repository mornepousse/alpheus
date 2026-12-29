//! The launcher's recent files and folders: their rank, their preview and the Open folder action.
//!
//! What the scan thread reads of them is `alpheus_launcher_kit::files`; `rank` is their order,
//! `preview` the pane of one, `show` what Open folder runs (its glue is `launcher::show`).

pub mod action_row;
pub mod preview;
pub mod rank;
pub mod row_action;
pub mod show;
#[cfg(test)]
pub(crate) mod tests;
