//! The Automations page's rows: the table's keys of the page, as `generic` makes them, with the
//! night light's group (its own fields, `night.rs`) and the rows whose feature is off for a reason
//! the person can read: the module they work through is not in `modules`, or no `[shield]` /
//! `[voice] stt`.
//!
//! Never:
//! - hide a row but Trusted Wi-Fi (`generic`): a dim row says why;
//! - decide what a value means: the daemon's checks do.
//!
//! See: docs/features/settings.md, docs/features/control-center.md (Settings).

use super::super::rows::{RowView, list_of};
use super::generic;
use alpheus_common::settings::keys::Page;
use alpheus_common::wire::settings::SettingsBody;

/// The module a row's feature works through, and the reason when it is not in `modules`.
const NEEDS_MODULE: &[(&str, &str, &str)] = &[
    ("timer.work", "timer", "no timer module in bar.toml"),
    ("timer.short_break", "timer", "no timer module in bar.toml"),
    ("timer.long_break", "timer", "no timer module in bar.toml"),
    ("timer.rounds", "timer", "no timer module in bar.toml"),
    ("displays.auto", "displays", "no displays module in bar.toml"),
    ("battery.charge_limit", "battery", "no battery module in bar.toml"),
];

pub(super) fn rows(body: &SettingsBody) -> Vec<RowView> {
    let modules = body.rows.iter().find(|r| r.key.path == "modules").map(|r| list_of(&r.value)).unwrap_or_default();
    let mut rows = generic(body, Page::Automations);
    for v in &mut rows {
        if let Some((_, module, why)) = NEEDS_MODULE.iter().find(|(path, ..)| *path == v.key.path)
            && !modules.iter().any(|m| m == module)
        {
            v.dim = Some(why);
        }
        // `""` is a limit left alone: no word of the chooser, read as `unset`.
        if v.key.path == "battery.charge_limit" && v.value.is_empty() {
            v.value = "unset".into();
        }
    }
    rows
}

#[cfg(test)]
mod tests;
