//! The center taking a change of `[notifications]` while it runs (the control center's settings):
//! the next bubble, the stack and the history follow, what is on screen keeps the time it was given.
//!
//! Never:
//! - touch a bubble already timed: its expiry was armed with the time it was shown with;
//! - log: a value here is the user's (the rules name apps).

use super::{Center, Rule, Timeouts};
use crate::config::NotificationsConfig;
use std::time::Instant;

impl Center {
    /// Takes `cfg`'s timeouts, count, history and rules as they stand now. The history is trimmed
    /// at once (the newest stay) and the bubbles pushed out by a smaller count, or let in by a
    /// larger one, are timed again from `now`.
    pub fn reconfigure(&mut self, cfg: &NotificationsConfig, now: Instant) {
        self.timeouts = Timeouts::of(cfg);
        self.max_visible = usize::from(cfg.max_visible);
        self.history = usize::from(cfg.history);
        self.rules = cfg.rules.iter().map(Rule::of).collect();
        self.trim();
        self.arm(now);
    }
}
