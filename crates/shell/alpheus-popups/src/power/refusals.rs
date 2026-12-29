//! What `--power` answers when the menu cannot open.

use alpheus_config::bar::bar_config::BarConfig;

/// What `--power` answers when the menu has nothing to show (no `[quick]` session command shown
/// and no `[[power.entry]]`).
pub fn power_refusal(config: &BarConfig) -> Option<&'static str> {
    if !alpheus_bar::layout::segments::any_power_rows(config) {
        return Some("no power menu row is set ([quick] lock, logout, reboot, poweroff, or [[power.entry]])");
    }
    None
}

/// What `--power` answers when it cannot open the menu now: no command, or no bar (`has_anchor`
/// false). Decided before anything is closed, so a refused verb leaves an open launcher alone.
pub fn power_open_refusal(config: &BarConfig, has_anchor: bool) -> Option<&'static str> {
    if let Some(refusal) = power_refusal(config) {
        return Some(refusal);
    }
    if !has_anchor {
        return Some("no bar to open the power menu under");
    }
    None
}
