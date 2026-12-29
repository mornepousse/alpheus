//! What the control center and the daemon ask of the controller: a try, its keep or revert, the shutdown.

use super::{BUSY, Controller, Flight, Purpose, REFUSED, WATCHDOG};
use crate::control::action::DisplayAction;
use crate::control::reply_to::ReplyTo;
use crate::model::target::{NO_SCREEN, is_noop, targets};
use alpheus_common::displays::step::Step;
use alpheus_common::displays::wire::trial_end::TrialEnd;
use std::time::Instant;

impl Controller {
    /// The daemon stops: the state from before a trial, open or flying, is sent back (sent even
    /// when the heads still show it: the try may land yet). Its answer is not waited for.
    pub fn shutdown(&mut self, now: Instant) -> Vec<DisplayAction> {
        let before = match (self.trial.take(), self.flight.take_if(|f| matches!(f.purpose, Purpose::Try { .. }))) {
            (Some(t), _) => t.before,
            (None, Some(Flight { purpose: Purpose::Try { before, .. }, .. })) => before,
            _ => return Vec::new(),
        };
        let targets = self.placed(&before);
        self.send_as(targets, Purpose::Revert, true, 0, now + WATCHDOG, now)
    }

    /// Starts a trial of `steps`. `Err` answers at once; with `Ok`, the
    /// answer comes as a `Reply(Try, ..)` action, now or later.
    pub fn try_(&mut self, steps: &[Step], now: Instant) -> Result<Vec<DisplayAction>, &'static str> {
        if self.busy() || self.stale.is_some() {
            return Err(BUSY);
        }
        let ok = vec![DisplayAction::Reply(ReplyTo::Try, Ok(()))];
        // Nothing asked, or nothing would change: nothing to try.
        if steps.is_empty() {
            return Ok(ok);
        }
        let t = targets(&self.heads, steps).map_err(|e| if e == NO_SCREEN { NO_SCREEN } else { REFUSED })?;
        if is_noop(&self.heads, &t) {
            return Ok(ok);
        }
        self.ended = None;
        let before = self.remember(self.current());
        self.trial_seen = true;
        Ok(self.send(t, Purpose::Try { before, asked: None }, 0, now + WATCHDOG, now))
    }

    pub fn keep(&mut self, now: Instant) -> Vec<DisplayAction> {
        if let Some(asked) = self.asked() {
            asked.get_or_insert(TrialEnd::Kept);
            return Vec::new();
        }
        if self.trial.take().is_none() {
            return Vec::new();
        }
        self.end(TrialEnd::Kept);
        self.settle(false, true, now)
    }

    pub fn revert(&mut self, now: Instant) -> Vec<DisplayAction> {
        if let Some(asked) = self.asked() {
            *asked = Some(TrialEnd::Reverted);
            return Vec::new();
        }
        let Some(t) = self.trial.take() else { return Vec::new() };
        self.end(TrialEnd::Reverted);
        self.restore(&t, now)
    }

    /// What a try in flight will do once its trial opens.
    fn asked(&mut self) -> Option<&mut Option<TrialEnd>> {
        match &mut self.flight {
            Some(Flight { purpose: Purpose::Try { asked, .. }, .. }) => Some(asked),
            _ => None,
        }
    }
}
