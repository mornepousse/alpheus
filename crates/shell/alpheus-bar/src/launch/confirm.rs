//! `ConfirmStep`, the question before a reboot, a power off or anything that asks first. It is
//! asked by a first activation, confirmed by a second within CONFIRM, never before CONFIRM_AFTER.
//! Pure: nothing here runs a command or arms a timer.
//!
//! Never:
//! - confirm too early or too late: a second activation counts only from `CONFIRM_AFTER` and until
//!   `CONFIRM`, so a double click and a held Enter never reboot (docs/decisions.md, "Reboot and
//!   power off ask first, and a second activation confirms from 0.4 s to 3 s").
//!
//! See: docs/features/power.md, docs/features/quick-settings.md ("Reboot and power off").

use super::session::Session;
use std::time::{Duration, Instant};

/// How long "Reboot? ⏎" waits for its second activation.
pub const CONFIRM: Duration = Duration::from_secs(3);
/// The second activation counts only this long after the question showed (2026-10-11): a
/// double click or a double Enter never confirms.
pub const CONFIRM_AFTER: Duration = Duration::from_millis(400);
/// A question with more than this still to run was asked under CONFIRM_AFTER ago: too soon.
const TOO_SOON: Duration = CONFIRM.saturating_sub(CONFIRM_AFTER);

/// What an activation of an entry does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConfirmStep {
    /// Run its command now: lock and log out at once, reboot and power off on the confirming one.
    Run,
    /// The question shows (or shows again): the entry asks first.
    Ask,
    /// Too soon after the question (a double click, a double Enter): nothing; the question stays.
    Wait,
}

/// An activation of `s` at `now`, `question` the one pending ("Reboot? ⏎" until that instant):
/// lock and log out run at once; reboot and power off ask (`ask`).
pub fn activate(question: &mut Option<(Session, Instant)>, s: Session, now: Instant) -> ConfirmStep {
    if !s.asks() {
        *question = None;
        return ConfirmStep::Run;
    }
    ask(question, s, now)
}

/// A question `q` at `now`, `question` the one pending until that instant: asked on a first
/// activation, answered on a second within CONFIRM, one inside CONFIRM_AFTER ignored. Another
/// question, or an expired one, never answers it: `q` asks its own.
pub fn ask<Q: PartialEq + Clone>(question: &mut Option<(Q, Instant)>, q: Q, now: Instant) -> ConfirmStep {
    match question {
        Some((c, until)) if *c == q && now < *until && until.saturating_duration_since(now) > TOO_SOON => ConfirmStep::Wait,
        Some((c, until)) if *c == q && now < *until => {
            *question = None;
            ConfirmStep::Run
        }
        _ => {
            *question = Some((q, now + CONFIRM));
            ConfirmStep::Ask
        }
    }
}

/// At `now`: what waits until an instant (a question, a list's `failed` mark) gone once that passed;
/// true when it just went (its row redrawn).
pub fn expire<Q>(question: &mut Option<(Q, Instant)>, now: Instant) -> bool {
    if question.as_ref().is_some_and(|(_, at)| *at <= now) {
        *question = None;
        true
    } else {
        false
    }
}
