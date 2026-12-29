//! `Outcome`, where a Wi-Fi attempt stands after a state or the clock.
//!
//! Never: format the password or the field with `Debug`, run a command, read a clock, or panic.
//! See: docs/features/quick-settings.md

use crate::panel::quick_action::QuickAction;

/// Where an attempt stands after a state or the clock.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Outcome {
    Waiting,
    /// Activated on its SSID: done.
    Connected,
    /// NetworkManager (or its Wi-Fi device) went: nothing left to clean.
    Gone,
    /// Why, for the log, and the cleanup to run: its new profile, while still saved.
    Failed {
        why: &'static str,
        cleanup: Option<QuickAction>,
    },
}
