//! `Countdown`, a row counting down before it runs, and its log lines.

use crate::power::{power_action::PowerAction, power_entry::PowerEntry};
use std::time::Instant;

/// A row counting down before it runs: armed by its confirming activation (by its activation for a
/// row that does not ask), it runs at `ends`; `left` is the whole seconds drawn. It lives in
/// `Power`, so it goes with the menu. See docs/decisions.md, "The power menu's countdown lives and
/// dies with the menu".
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Countdown {
    pub entry: PowerEntry,
    pub ends: Instant,
    pub left: u8,
}

/// The log line of a change of the menu's countdown, from the row counting `before` a call to the
/// one `after` it, given the call's `action`: "power: countdown power off" (or "entry 2") when one
/// starts, "power: countdown cancelled" when one goes without running. Its end logs nothing here:
/// the row's run is logged by `spawn_session`. Fixed words only, never a name or a command.
pub fn countdown_log(before: Option<PowerEntry>, after: Option<PowerEntry>, action: PowerAction) -> Option<String> {
    match (before, after) {
        (None, Some(e)) => Some(format!("power: countdown {}", e.word())),
        (Some(_), None) if !matches!(action, PowerAction::RunAndClose(_)) => Some("power: countdown cancelled".into()),
        _ => None,
    }
}
