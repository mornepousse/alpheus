//! `Question`, what the panel waits on for a second activation.
//!
//! Never: read a clock, run a command, or panic.
//! See: docs/features/quick-settings.md

use alpheus_bar::launch::session::Session;

/// Bluetooth device's "Forget? ⏎" (by object path).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Question {
    Session(Session),
    Forget(String),
}
