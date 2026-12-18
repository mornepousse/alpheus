//! The four pages of the Settings tab: which rows each shows. A page's file turns the table's keys
//! of that page into rows (`generic` does it for every key, as the table says); a page that has
//! rows of its own (a group, a picker) says so in its file.
//!
//! Never:
//! - show a key the table does not list on that page, or one the daemon did not send;
//! - hide a row whose feature is off for a reason the person cannot change here: it is drawn dim
//!   with the reason (`dim`), except the ones the spec names (Trusted Wi-Fi without `[shield]`).
//!
//! See: docs/features/settings.md, docs/features/control-center.md (Settings).

mod automations;
mod bar;
mod launcher;
mod notifications;

use super::rows::{RowView, row_view};
use alpheus_common::settings::keys::Page;
use alpheus_common::wire::settings::SettingsBody;

/// The rows of `page` from the daemon's reply.
pub(super) fn rows(page: Page, body: &SettingsBody) -> Vec<RowView> {
    match page {
        Page::Bar => bar::rows(body),
        Page::Launcher => launcher::rows(body),
        Page::Notifications => notifications::rows(body),
        Page::Automations => automations::rows(body),
        Page::Appearance => Vec::new(),
    }
}

/// Why a word of a list is dim (the Notifications page's OSD kinds), given the modules in use.
pub(super) fn entry_dim(modules: Vec<String>, path: &str, text: &str) -> Option<&'static str> {
    notifications::entry_dim(modules, path, text)
}

/// One row per key of `page`, in the table's order, for the keys the daemon sent: Trusted Wi-Fi
/// only with a configured `[shield]`, Dictation limit dim without `[voice] stt`.
pub(super) fn generic(body: &SettingsBody, page: Page) -> Vec<RowView> {
    body.rows
        .iter()
        .filter(|r| r.key.page == page)
        .filter(|r| r.key.path != "auto.shield.trusted_wifi" || body.shield)
        .map(|r| {
            let mut v = row_view(r.key, r);
            if r.key.path == "voice.max_seconds" && !body.stt {
                v.dim = Some("[voice] stt is not set in bar.toml");
            }
            v
        })
        .collect()
}
