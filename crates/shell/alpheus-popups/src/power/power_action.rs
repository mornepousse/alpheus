//! `PowerAction`, what the power menu asks of its wiring.

use crate::power::power_entry::PowerEntry;

/// What a key, the pointer or the timer asks of the wiring (`app.rs`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PowerAction {
    /// The menu did not change.
    Nothing,
    /// The menu changed: draw its rows again.
    Redraw,
    /// Escape: close the menu.
    Close,
    /// Spawn this row's command, then close the menu.
    RunAndClose(PowerEntry),
}
