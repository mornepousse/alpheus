//! `TimerAction`, what a key, the pointer or the wheel asks of the wiring.

use crate::focus::change::Change;

/// What a key, the pointer or the wheel asks of the wiring.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TimerAction {
    /// Nothing happened.
    Nothing,
    /// Only what is shown changed (the selection, the length): draw the popup again.
    Redraw,
    Close,
    /// Make this change to the timer.
    Do(Change),
    /// Cancel the scheduled shutdown.
    CancelShutdown,
}
