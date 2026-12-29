//! The Displays tab's trial: sending a plan, the "Keep these settings?" box and its answer.

use super::KEEP_DELAY;
use super::keep::Keep;
use super::placement::describe_step;
use super::trial::Trial;
use crate::app::center::App;
use crate::run::worker::op::Op;
use crate::state::overlay::Overlay;
use alpheus_ipc::displays::output::short_names;
use alpheus_ipc::displays::plan::Plan;
use alpheus_ipc::displays::wire::trial_end::TrialEnd;
use std::time::Instant;

impl App {
    /// A trial is waiting for Keep or Cancel (or for the daemon's answer): closing reverts it.
    pub fn trial_open(&self) -> bool {
        self.displays.trial.is_some()
    }

    /// Is a display change already in progress? (Warns with a message.)
    pub(super) fn displays_busy(&mut self, now: Instant) -> bool {
        let msg = if self.displays.trial.is_some() {
            "Displays: a change is already in progress"
        } else if self.displays.awaiting_read {
            "Displays: waiting for a fresh read"
        } else {
            return false;
        };
        self.toast(msg.into(), true, now);
        true
    }

    /// Closes the "Keep these settings?" box if it is the one open.
    pub(super) fn close_keep(&mut self) {
        if matches!(self.overlay, Overlay::Keep(_)) {
            self.overlay = Overlay::None;
        }
    }

    /// Sends `plan` to the daemon and opens "Keep these settings?".
    pub(crate) fn start_trial(&mut self, title: String, plan: Plan, notes: Vec<String>, now: Instant) {
        if plan.steps.is_empty() {
            self.toast(format!("{title}: nothing to change"), false, now);
            return;
        }
        let Some(before) = self.data.displays.ready() else {
            self.toast("Displays: unknown state".into(), true, now);
            return;
        };
        let labels = short_names(before);
        let summary = plan.steps.iter().map(|s| describe_step(s, before, &labels)).collect();
        let displaylink = plan.steps.iter().any(|s| before.iter().any(|o| o.name == s.output && o.displaylink));
        self.displays.trial =
            Some(Trial { title, plan: plan.clone(), summary, notes, displaylink, deadline: None, remaining: KEEP_DELAY.as_secs() });
        (self.displays.following, self.displays.told) = (true, None);
        self.overlay = Overlay::Keep(Keep::default());
        self.send_op(Op::TryDisplays(plan));
    }

    /// The trial is over on this side: Keep (already told) or a revert (told once the daemon
    /// reports it). Nothing is planned on the outputs until they are read again.
    pub(super) fn end_trial(&mut self, keep: bool) {
        self.displays.told = keep.then_some(TrialEnd::Kept);
        self.displays.awaiting_read = true;
        self.send_op(if keep { Op::KeepDisplays } else { Op::RevertDisplays });
    }

    /// Keep (only once applied) or Cancel (roll back, also while applying: the revert follows
    /// the try in the worker's queue).
    pub(crate) fn keep_answer(&mut self, keep: bool) {
        if keep {
            let answered = match &self.displays.trial {
                Some(trial) => trial.deadline.is_some(),
                None => false,
            };
            if answered {
                self.displays.trial = None;
                self.close_keep();
                // "Settings kept" once the daemon answers (it may have restarted).
                self.end_trial(true);
            }
        } else if self.displays.trial.take().is_some() {
            self.close_keep();
            self.end_trial(false);
        }
    }
}
