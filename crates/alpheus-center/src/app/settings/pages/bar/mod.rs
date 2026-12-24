//! The Bar page's rows: the table's keys of the page, as `generic` makes them. Its lists are the
//! modules (the cells in the bar's order, then a dim line and the features that draw none), the
//! resources shown, the fallback fonts and the disks measured (four at most); `lists/mod.rs` draws them.
//!
//! See: docs/features/settings.md, docs/features/control-center.md (Settings).

use super::super::rows::RowView;
use super::generic;
use alpheus_common::settings::keys::page::Page;
use alpheus_common::wire::settings::SettingsBody;

pub(super) fn rows(body: &SettingsBody) -> Vec<RowView> {
    generic(body, Page::Bar)
}

#[cfg(test)]
mod tests;
