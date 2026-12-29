//! The trial of a try: opened, judged against each `done`, adopted, and restored at its end.

use super::place::{assign, now_target};
use super::{Controller, Kept, Purpose, TRIAL, Trial, WATCHDOG};
use crate::control::action::DisplayAction;
use alpheus_common::displays::wire::trial_end::TrialEnd;
use std::time::Instant;

impl Controller {
    pub(super) fn open_trial(
        &mut self,
        before: Vec<Kept>,
        applied: Vec<Kept>,
        confirmed: bool,
        done_since: bool,
        now: Instant,
    ) -> Vec<DisplayAction> {
        self.trial = Some(Trial { before, applied, deadline: now + TRIAL, confirmed, adopted: false });
        if !done_since {
            return Vec::new();
        }
        // A screen may have gone while it waited. A `done` that no longer
        // shows the state from before carried our result: adopted now, so
        // the next `done` is judged. One still showing it may predate our
        // change: the next `done` is adopted instead.
        let out = self.check_trial(false, now);
        if self.trial.as_ref().is_some_and(|t| !self.shows(&t.before)) {
            self.adopt();
        }
        out
    }

    /// A keep or a revert asked while the try flew, on the trial it opened (unless a lost screen
    /// already ended it).
    pub(super) fn run_asked(&mut self, asked: Option<TrialEnd>, now: Instant) -> Vec<DisplayAction> {
        let Some(how) = asked else { return Vec::new() };
        let Some(t) = self.trial.take() else { return Vec::new() };
        self.end(how);
        if how == TrialEnd::Reverted { self.restore(&t, now) } else { Vec::new() }
    }

    /// The trial's own screens, as the heads now report them, become what
    /// was applied (a screen plugged meanwhile is not part of it).
    fn adopt(&mut self) {
        let Some(t) = &self.trial else { return };
        let on = assign(&self.heads, &t.applied);
        let ours = self.heads.iter().zip(on).filter(|(_, k)| k.is_some()).map(|(h, _)| now_target(h)).collect();
        let applied = self.remember(ours);
        if let Some(t) = self.trial.as_mut() {
            t.applied = applied;
            t.adopted = true;
        }
    }

    /// A trial against the heads: a lost screen reverts the rest. With
    /// `judge`, the first `done` after the answer is adopted as what was
    /// applied (unconfirmed, unless it still shows the state from before:
    /// the change may land later); a later state other than that one ends
    /// it as changed elsewhere.
    pub(super) fn check_trial(&mut self, judge: bool, now: Instant) -> Vec<DisplayAction> {
        let Some(t) = &self.trial else { return Vec::new() };
        if self.lost(&t.applied) {
            let Some(t) = self.trial.take() else { return Vec::new() };
            self.end(TrialEnd::ScreenLost);
            return self.restore(&t, now);
        }
        if !judge {
            return Vec::new();
        }
        if !t.adopted {
            if t.confirmed || !self.shows(&t.before) {
                self.adopt();
            }
        } else if !self.shows(&t.applied) {
            self.trial = None;
            self.end(TrialEnd::ChangedElsewhere);
        }
        Vec::new()
    }

    /// The trial's state from before on the heads still there; the others stay as they are.
    /// Sent even when the heads already show it while they may predate the trial's change (not
    /// adopted yet): that change can still land.
    pub(super) fn restore(&mut self, t: &Trial, now: Instant) -> Vec<DisplayAction> {
        let targets = self.placed(&t.before);
        self.send_as(targets, Purpose::Revert, !t.adopted, 0, now + WATCHDOG, now)
    }
}
