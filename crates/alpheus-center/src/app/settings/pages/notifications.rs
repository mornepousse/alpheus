//! The Notifications page's rows: the table's keys of the page, as `generic` makes them.

use super::super::rows::RowView;
use super::generic;
use alpheus_common::settings::keys::Page;
use alpheus_common::wire::settings::SettingsBody;

pub(super) fn rows(body: &SettingsBody) -> Vec<RowView> {
    generic(body, Page::Notifications)
}
