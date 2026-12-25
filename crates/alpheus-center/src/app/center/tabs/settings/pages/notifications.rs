//! The Notifications page's rows: the bubbles' keys, the rules, the failed-units notice, the OSD's.
//! The OSD's are which pills, then
//! how long. A row whose module is not in `modules` is drawn dim with what to add, never hidden;
//! the OSD's `dnd` pill is dim on its own without the notification server.
//!
//! Never: hide a row, or decide what the daemon would refuse (it checks, with the file's words).

use super::super::rows::{RowView, list_of};
use super::generic;
use alpheus_common::settings::keys::page::Page;
use alpheus_common::wire::settings::SettingsBody;

const NEEDS_NOTIFICATIONS: &str = "needs \"notifications\" in modules";
const NEEDS_PRIVACY: &str = "needs \"privacy\" in modules";
const NEEDS_OSD: &str = "needs \"osd\" in modules";
const NEEDS_FAILED: &str = "needs \"failed\" in modules";

pub(super) fn rows(body: &SettingsBody) -> Vec<RowView> {
    let modules = body.rows.iter().find(|r| r.key.path == "modules").map(|r| list_of(&r.value)).unwrap_or_default();
    let has = |m: &str| modules.iter().any(|x| x == m);
    let mut rows = generic(body, Page::Notifications);
    for r in &mut rows {
        r.dim = match r.key.path {
            p if p.starts_with("notifications.") && !has("notifications") => Some(NEEDS_NOTIFICATIONS),
            "notifications.dnd_while_sharing" if !has("privacy") => Some(NEEDS_PRIVACY),
            p if p.starts_with("osd.") && !has("osd") => Some(NEEDS_OSD),
            "failed.notify" if !has("failed") => Some(NEEDS_FAILED),
            "failed.notify" if !has("notifications") => Some(NEEDS_NOTIFICATIONS),
            _ => None,
        };
    }
    // Which pills come before how long they stay.
    if let (Some(t), Some(k)) =
        (rows.iter().position(|r| r.key.path == "osd.timeout_ms"), rows.iter().position(|r| r.key.path == "osd.kinds"))
        && t < k
    {
        rows.swap(t, k);
    }
    rows
}

/// Why the word `text` of the list `path` is not live: the OSD's `dnd` pill reads the notification
/// server, which the `modules` list has to start.
pub(in crate::app::center::tabs::settings) fn entry_dim(modules: Vec<String>, path: &str, text: &str) -> Option<&'static str> {
    (path == "osd.kinds" && text == "dnd" && !modules.iter().any(|m| m == "notifications")).then_some(NEEDS_NOTIFICATIONS)
}
