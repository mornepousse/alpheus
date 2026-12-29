//! What the Displays tab does with the daemon's reads: the outputs, how its trial stands, a queued profile.

use crate::app::center::App;
use crate::app::center::tabs::displays::placement::remaining;
use crate::run::worker::domain::Domain;
use crate::state::loadable::Loadable;
use crate::state::overlay::Overlay;
use alpheus_common::backends::result::BResult;
use alpheus_ipc::displays::wire::Snapshot;
use alpheus_ipc::displays::wire::status::Status;
use alpheus_ipc::displays::wire::trial_state::TrialState;
use std::time::{Duration, Instant};

// The tab's words for the daemon's status (the daemon's own, as it answers them in an error).
use alpheus_ipc::displays::wire::{ERROR_NO_MANAGER as NO_MANAGER, ERROR_OFF as OFF};

impl App {
    /// The daemon's snapshot (or why there is none): the outputs, how its trial stands, then a
    /// profile requested from the palette, the panel of an unplugged output.
    pub(crate) fn displays_read(&mut self, r: BResult<Snapshot>, now: Instant) {
        self.queued_expiry(now);
        let snapshot = match r {
            Ok(s) => s,
            Err(e) => {
                self.data.displays = Loadable::Failed(e.to_string());
                // Failed read: a queued profile won't be applied much later.
                self.displays.queued_profile = None;
                return;
            }
        };
        self.data.displays = match snapshot.status {
            Status::Ready => Loadable::Ready(snapshot.outputs),
            Status::Off => Loadable::Failed(OFF.into()),
            Status::NoManager => Loadable::Failed(NO_MANAGER.into()),
        };
        self.trial_read(snapshot.trial, now);
        self.trial_gone(snapshot.trial, now);
        let Some(outs) = self.data.displays.ready().cloned() else {
            self.displays.queued_profile = None;
            return;
        };
        // Read that comes after any answer (reads in flight during a change are discarded): a
        // reliable base going forward, unless a configuration still flies or its end was just
        // reported (the outputs may predate the compositor's `done`).
        // Another alpheus's trial open: its screens may be rolled back, wait for its end too.
        self.displays.awaiting_read = match snapshot.trial {
            TrialState::Busy | TrialState::Ended(_) => true,
            TrialState::Open { .. } => self.displays.trial.is_none(),
            TrialState::None => false,
        };
        if let Overlay::Panel(p) = &self.overlay
            && !outs.iter().any(|o| o.name == p.output)
        {
            let msg = format!("Displays: {} unplugged, setting abandoned", p.output);
            self.overlay = Overlay::None;
            self.toast(msg, true, now);
        }
        self.displays.profile_sel = self.displays.profile_sel.min(self.displays.profiles.len());
        // A queued profile waits for the unlock.
        if !self.displays.awaiting_read
            && let Some(name) = self.displays.queued_profile.take()
        {
            self.apply_display_profile(&name, now);
        }
    }

    /// The daemon's trial: its seconds left bring the countdown forward; an end closes the Keep
    /// box and is told once. Also fed by a read dropped while an action is pending: an end is
    /// reported once.
    pub(in crate::app) fn trial_read(&mut self, state: TrialState, now: Instant) {
        match state {
            TrialState::None => self.displays.told = None,
            // A configuration with the compositor: an end, if any, comes after it.
            TrialState::Busy => {}
            TrialState::Open { seconds_left } => {
                if let Some(t) = &mut self.displays.trial
                    && let Some(deadline) = t.deadline
                {
                    let theirs = now + Duration::from_secs(seconds_left.into());
                    t.deadline = Some(deadline.min(theirs));
                    t.remaining = remaining(deadline.min(theirs), now);
                }
            }
            TrialState::Ended(end) => {
                if self.displays.trial.take().is_some() {
                    self.close_keep();
                    self.tell_end(end, now);
                } else if !self.displays.following {
                    return; // another alpheus's trial
                } else if self.displays.told != Some(end) {
                    self.tell_end(end, now);
                }
                self.displays.told = Some(end);
            }
        }
    }

    /// A fresh read (no action of this tab's in flight) with no trial in the daemon while this
    /// tab counts down an answered try: the daemon restarted, or the trial ended unseen. The box
    /// closes; there is nothing left to keep or revert.
    fn trial_gone(&mut self, state: TrialState, now: Instant) {
        let answered = match &self.displays.trial {
            Some(trial) => trial.deadline.is_some(),
            None => false,
        };
        if state != TrialState::None || !answered || self.is_pending(Domain::Displays) {
            return;
        }
        self.displays.trial = None;
        self.close_keep();
        self.inform("Displays: the trial ended", now);
    }
}
