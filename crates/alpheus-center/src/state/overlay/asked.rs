//! `Asked`, what a confirmation asks about.

use crate::app::center::tabs::settings;
use alpheus_common::backends::power::action::PowerAction;

/// What a confirmation box asks about: a session action, or one of the power menu's own rows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Asked {
    Session(PowerAction),
    /// A `[[power.entry]]` row, by position in the file.
    Row(usize),
    /// A change of the Settings tab that restarts the daemon: the key and value to send on Yes, and
    /// why it restarts (the daemon's phrase).
    Setting {
        key: &'static str,
        value: String,
        reason: String,
    },
    /// Reset this page of the Settings tab.
    ResetPage(alpheus_common::settings::keys::page::Page),
    /// A reset that restarts the daemon (a key's or a page's), and why (the daemon's phrase).
    Reset {
        target: settings::reset_target::ResetTarget,
        reason: String,
    },
}

impl Asked {
    /// The sentence of a Settings question (a restart, a page reset); None for a power one.
    pub fn settings_question(&self) -> Option<String> {
        match self {
            Asked::Setting { reason, .. } | Asked::Reset { reason, .. } => {
                Some(format!("The bar restarts {reason}. Notification and clipboard histories are cleared."))
            }
            Asked::ResetPage(page) => Some(format!("Reset {} settings?", settings::page_noun(*page))),
            Asked::Session(_) | Asked::Row(_) => None,
        }
    }
}
