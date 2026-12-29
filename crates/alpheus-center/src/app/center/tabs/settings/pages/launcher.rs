//! The Launcher page's rows: the table's keys of the page, as `generic` makes them.

use super::super::rows::RowView;
use super::generic;
use alpheus_common::settings::keys::page::Page;
use alpheus_ipc::wire::settings::SettingsBody;

pub(super) fn rows(body: &SettingsBody) -> Vec<RowView> {
    generic(body, Page::Launcher)
}
