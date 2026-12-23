//! `Pace`, a slider's pace: one command per window, the latest level only.
//!
//! Never: read a clock (the caller passes `now`), run a command, or panic.
//! See: docs/decisions.md ("A slider sends one level per 150 ms window and keeps showing it")

use super::follow::COALESCE;
use std::time::Instant;

/// A slider's pace: the window opened by the last command it sent, and whether a newer level
/// waits for that window's end. Only the latest level goes, one command per window.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Pace {
    pub until: Option<Instant>,
    pub waiting: bool,
}

impl Pace {
    /// A new level at `now`: true when it goes at once (a window opens), false when it waits.
    pub(super) fn ask(&mut self, now: Instant) -> bool {
        if self.until.is_some_and(|u| now < u) {
            self.waiting = true;
            return false;
        }
        self.until = Some(now + COALESCE);
        self.waiting = false;
        true
    }

    /// At `now`: None while the window runs (or none is open); Some(true) when the waiting level
    /// goes now (a new window opens); Some(false) when the window ended with nothing waiting.
    pub(super) fn due(&mut self, now: Instant) -> Option<bool> {
        if !self.until.is_some_and(|u| u <= now) {
            return None;
        }
        let send = std::mem::take(&mut self.waiting);
        self.until = send.then_some(now + COALESCE);
        Some(send)
    }
}
