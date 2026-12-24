//! `PasswordQuiet`, the window after a password prompt in which no copy is kept.

use std::time::{Duration, Instant};

/// Selections this soon after a `--password` prompt closed are skipped unread.
pub const PASSWORD_QUIET: Duration = Duration::from_secs(5);

/// Whether an alpheus `--password` prompt is open, or closed at some instant: the quiet window's
/// inputs (the launcher stamps them, the verdict asks).
#[derive(Debug, Default)]
pub struct PasswordQuiet {
    open: bool,
    closed_at: Option<Instant>,
}

impl PasswordQuiet {
    pub fn opened(&mut self) {
        self.open = true;
    }

    pub fn closed(&mut self, now: Instant) {
        self.open = false;
        self.closed_at = Some(now);
    }

    /// A close whose prompt kind is unknown (after a panic): stamped only if one was open, so
    /// a launcher that was never a password prompt starts no window.
    pub fn closed_if_open(&mut self, now: Instant) {
        if self.open {
            self.closed(now);
        }
    }

    pub fn active(&self, now: Instant) -> bool {
        in_quiet_window(self.open, self.closed_at, now)
    }
}

/// A password prompt is open, or closed less than `PASSWORD_QUIET` ago.
pub fn in_quiet_window(prompt_open: bool, closed_at: Option<Instant>, now: Instant) -> bool {
    prompt_open || closed_at.is_some_and(|t| now.saturating_duration_since(t) < PASSWORD_QUIET)
}
