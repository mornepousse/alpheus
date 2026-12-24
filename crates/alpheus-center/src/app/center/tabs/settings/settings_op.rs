//! `SettingsOp`, a change the Settings tab asks the daemon for.

use alpheus_common::settings::keys::page::Page;

/// A change, a reset or a question for the daemon. The key is the table's own (`&'static`), so a
/// request can only name a key the table lists.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SettingsOp {
    Set {
        key: &'static str,
        value: String,
    },
    /// Would this value pass, and would it restart the daemon? Nothing changes.
    Check {
        key: &'static str,
        value: String,
    },
    Reset(&'static str),
    ResetPage(Page),
    /// Would this reset restart the daemon? Nothing changes.
    CheckReset(&'static str),
    CheckResetPage(Page),
    /// The page's saved lines, in the user file's words.
    Toml(Page),
    /// The apps of the notification history, newest first.
    Apps,
}

impl SettingsOp {
    /// Whether the daemon's answer is more than done.
    pub fn answers(&self) -> bool {
        matches!(
            self,
            SettingsOp::Check { .. } | SettingsOp::CheckReset(_) | SettingsOp::CheckResetPage(_) | SettingsOp::Toml(_) | SettingsOp::Apps
        )
    }
}
