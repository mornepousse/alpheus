//! The configuration in flight: sent, re-sent, answered, and what settles once it is over.

use super::{Answer, Controller, DEBOUNCE, Flight, INVALID, LOG_INVALID, LOG_REFUSED, Purpose, REFUSED, WATCHDOG};
use crate::control::action::DisplayAction;
use crate::control::reply_to::ReplyTo;
use crate::model::target::{Target, is_noop};
use alpheus_common::displays::wire::trial_end::TrialEnd;
use std::time::Instant;

impl Controller {
    /// Sends `targets`, or succeeds at once when they change nothing.
    pub(super) fn send(
        &mut self,
        targets: Vec<Target>,
        purpose: Purpose,
        resends: u8,
        watchdog: Instant,
        now: Instant,
    ) -> Vec<DisplayAction> {
        self.send_as(targets, purpose, false, resends, watchdog, now)
    }

    /// `send`; with `force`, sent even when the heads already show it.
    pub(super) fn send_as(
        &mut self,
        targets: Vec<Target>,
        purpose: Purpose,
        force: bool,
        resends: u8,
        watchdog: Instant,
        now: Instant,
    ) -> Vec<DisplayAction> {
        // The last screen: never a configuration with none enabled.
        if targets.iter().all(|t| t.state.is_none()) {
            return Vec::new();
        }
        self.debounce = None;
        let noop = !force && is_noop(&self.heads, &targets);
        let sent = if noop {
            Vec::new()
        } else {
            self.generation += 1;
            vec![DisplayAction::Send(self.generation, targets.clone())]
        };
        let targets = self.remember(targets);
        let behind = self.stale.is_some();
        self.flight = Some(Flight {
            generation: self.generation,
            purpose,
            targets,
            watchdog,
            resends,
            done_since: false,
            behind,
            own_done: false,
            resend: false,
            sent: !noop,
        });
        if noop {
            return self.answer(Answer::Applied, true, now);
        }
        sent
    }

    /// After a `cancelled`, the same configuration again on the heads there
    /// are now (each screen followed to its connector).
    pub(super) fn resend(&mut self, now: Instant) -> Vec<DisplayAction> {
        let Some(f) = self.flight.take() else { return Vec::new() };
        // A profile or a cap chosen for a set of screens that changed since: dropped, the new
        // set is evaluated after its debounce.
        if self.changed && matches!(f.purpose, Purpose::Auto { .. } | Purpose::Cap) {
            return self.settle(false, true, now);
        }
        let targets = self.placed(&f.targets);
        if targets.iter().all(|t| t.state.is_none()) {
            // Every screen it left on is gone: answered as refused.
            self.flight = Some(f);
            return self.answer(Answer::Refused, true, now);
        }
        // The first send's watchdog stands: a client's own wait does not restart.
        self.send(targets, f.purpose, f.resends + 1, f.watchdog, now)
    }

    /// The compositor's answer (`succeeded` or a refusal), or ours for a
    /// configuration never sent. `fresh`: the heads already show the outcome
    /// (else the cap waits for the `done`).
    pub(super) fn answer(&mut self, answer: Answer, fresh: bool, now: Instant) -> Vec<DisplayAction> {
        let Some(f) = self.flight.take() else { return Vec::new() };
        let mut out = Vec::new();
        let ok = answer == Answer::Applied;
        let mut announced = None;
        let (log, reply) = if answer == Answer::Invalid { (LOG_INVALID, INVALID) } else { (LOG_REFUSED, REFUSED) };
        if !ok {
            out.push(DisplayAction::Log(log));
        }
        if ok && !fresh && !f.own_done {
            self.stale = Some(now + WATCHDOG);
        }
        match f.purpose {
            Purpose::Try { before, asked } if ok => {
                out.push(DisplayAction::Reply(ReplyTo::Try, Ok(())));
                out.extend(self.open_trial(before, f.targets, true, f.own_done, now));
                out.extend(self.run_asked(asked, now));
            }
            Purpose::Try { .. } => out.push(DisplayAction::Reply(ReplyTo::Try, Err(reply))),
            // The screens did not come back: the TUI must not say they did.
            Purpose::Revert if !ok => self.ended = Some(TrialEnd::Refused),
            Purpose::Auto { profile } if ok && f.sent => announced = Some(profile),
            _ => {}
        }
        out.extend(self.settle(false, fresh || f.own_done, now));
        out.extend(announced.map(DisplayAction::ProfileApplied));
        out
    }

    /// Once nothing is in flight and no trial is open: a changed identity
    /// set (re)arms the debounce (only a `done` pushes it back), an
    /// unchanged one runs the cap (when `cap`: the heads are current).
    pub(super) fn settle(&mut self, from_done: bool, cap: bool, now: Instant) -> Vec<DisplayAction> {
        if self.busy() {
            // Run again when it ends: the identity set is compared then.
            self.debounce = None;
            return Vec::new();
        }
        if self.changed || self.evaluated.as_ref() != Some(&self.identities()) {
            if from_done || self.debounce.is_none() {
                self.debounce = Some(now + DEBOUNCE);
            }
            return Vec::new();
        }
        self.debounce = None;
        if cap { self.cap(now) } else { Vec::new() }
    }
}
