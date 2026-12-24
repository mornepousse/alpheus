//! How the control center's settings reach a running centre (`reconfigure`, `apps`).

use crate::notify::{
    center::{Center, Rule},
    timeouts::Timeouts,
};
use alpheus_common::wire::settings::MAX_APPS;
use alpheus_config::notify::{notifications_config::NotificationsConfig, notify_rule::NOTIFY_RULE_APP_MAX};
use std::time::Instant;

/// What the control center's settings do to a running center: a change reaches the next bubble, the
/// stack and the history at once, and what is on screen keeps the time it was given. These log
/// nothing (a rule names an app).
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

    /// The apps of the history, newest first, each once whatever its case, at most `MAX_APPS`: the
    /// names the rules' picker offers, each in the form the rule matcher compares (the app name, or
    /// the desktop entry of a sender that gave none), so a picked name matches the app's next
    /// notification. A name a rule could not hold (too long, empty) is left out.
    pub fn apps(&self) -> Vec<String> {
        let mut seen: Vec<String> = Vec::new();
        let mut out = Vec::new();
        for s in self.slots.iter().filter(|s| s.kept) {
            let name = if s.named { s.entry.app.trim() } else { s.entry.identity.trim() };
            if name.is_empty() || name.len() > NOTIFY_RULE_APP_MAX {
                continue;
            }
            let lower = name.to_lowercase();
            if seen.contains(&lower) {
                continue;
            }
            seen.push(lower);
            out.push(name.to_string());
            if out.len() == MAX_APPS {
                break;
            }
        }
        out
    }
}
