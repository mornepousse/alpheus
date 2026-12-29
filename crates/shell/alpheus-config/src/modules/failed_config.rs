//! `FailedConfig`, the `[failed]` section.

use serde::Deserialize;

/// `[failed]`: how the failed-units count is followed.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct FailedConfig {
    /// Also count the user manager's failed units (the session bus).
    pub user_units: bool,
    /// `Subscribe()` to systemd so that a change arrives at once (the icon is instant, and systemd
    /// and dbus-daemon send a signal per unit change to every subscriber; the default); false: the
    /// count is read on triggers only (a resume, `failed-refresh`, another domain's wake-up, a
    /// piggyback). See docs/decisions.md, "The failed-units count is pushed by a subscription, and
    /// read on triggers when it is off".
    pub subscribe: bool,
    /// A notification when the count rises.
    pub notify: bool,
}

impl Default for FailedConfig {
    fn default() -> Self {
        FailedConfig { user_units: true, subscribe: true, notify: false }
    }
}
