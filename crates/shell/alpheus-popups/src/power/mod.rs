//! The power menu's pure half: its rows, the selection, the keys, and the grid it draws.
//!
//! Never: read a clock (the caller passes `now`), read a file, start a thread or run a command, or
//!   panic.
//! See: docs/features/power.md, docs/decisions.md ("The power menu runs the `[quick]` commands, and
//!   `[power]` adds rows")

pub mod countdown;
pub mod keys;
pub mod menu;
pub mod power_action;
pub mod power_entry;
pub mod power_row;
pub mod refusals;

// What the daemon names from outside the power menu's own glue (the quick panel's session row, the popups' keys).
pub use countdown::countdown_log;
pub use keys::position_digit;
pub use power_action::PowerAction;
pub use power_entry::PowerEntry;

#[cfg(test)]
mod tests;
