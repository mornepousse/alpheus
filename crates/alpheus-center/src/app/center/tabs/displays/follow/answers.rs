//! What the Displays tab says and does when the worker answers a try, a keep or a revert, and as time passes.

use crate::app::center::App;
use crate::app::center::tabs::displays::KEEP_DELAY;
use crate::app::center::tabs::displays::placement::remaining;
use crate::run::worker::op::Op;
use alpheus_common::backends::result::BResult;
use alpheus_ipc::displays::wire::trial_end::TrialEnd;
use std::time::Instant;

// The tab's word for the daemon's answer to a keep or a revert with no trial left.
use alpheus_ipc::displays::wire::ERROR_NO_TRIAL as NO_TRIAL;

impl App {
    /// An informational line: the last message (`status.last`) and one toast.
    pub(super) fn inform(&mut self, msg: &str, now: Instant) {
        self.status.last = Some(msg.into());
        self.toast(msg.into(), false, now);
    }

    /// Tells how the daemon ended a trial: the last message (or its error line) and a toast.
    pub(super) fn tell_end(&mut self, end: TrialEnd, now: Instant) {
        let (msg, error) = match end {
            TrialEnd::Kept => ("Displays: settings kept", false),
            TrialEnd::Reverted => ("Displays: previous settings restored", false),
            TrialEnd::ScreenLost => ("Screen lost during the trial: rolling back to the previous state", true),
            TrialEnd::ChangedElsewhere => ("Displays changed elsewhere", false),
            TrialEnd::Refused => ("Displays: the compositor refused this configuration", true),
            TrialEnd::NoAnswer => ("Displays: no answer from the compositor", true),
        };
        if error {
            self.status.error = Some(msg.into());
        } else {
            self.status.last = Some(msg.into());
        }
        self.toast(msg.into(), error, now);
    }

    /// Worker thread's answer to a try, a keep or a revert.
    pub(crate) fn displays_done(&mut self, op: Op, r: BResult<()>, now: Instant) {
        self.displays.awaiting_read = true;
        match (op, r) {
            (Op::TryDisplays(plan), Ok(())) => {
                if let Some(t) = &mut self.displays.trial
                    && t.plan == plan
                    && t.deadline.is_none()
                {
                    t.deadline = Some(now + KEEP_DELAY);
                    t.remaining = KEEP_DELAY.as_secs();
                }
            }
            (Op::TryDisplays(plan), Err(e)) => {
                // Refused, or the daemon unreachable: nothing was applied.
                let is_ours = match &self.displays.trial {
                    Some(trial) => trial.plan == plan,
                    None => false,
                };
                if is_ours {
                    self.displays.trial = None;
                    self.close_keep();
                }
                let msg = format!("Displays: {e}");
                self.status.error = Some(msg.clone());
                self.toast(msg, true, now);
            }
            (Op::KeepDisplays, Ok(())) => self.inform("Displays: settings kept", now),
            // The daemon restarted: the trial it held is gone, nothing to keep or roll back.
            (Op::KeepDisplays | Op::RevertDisplays, Err(alpheus_common::backends::error::BackendError::Daemon(e))) if e == NO_TRIAL => {
                self.inform("Displays: the daemon restarted; its trial ended", now);
            }
            (op, Err(e)) => {
                let msg = match op {
                    Op::RevertDisplays => format!("Displays: rollback impossible: {e}"),
                    Op::KeepDisplays => format!("Displays: keep failed: {e}"),
                    _ => format!("Displays: {e}"),
                };
                self.status.error = Some(msg.clone());
                self.toast(msg, true, now);
            }
            _ => {}
        }
        self.refresh_tab(now);
    }

    /// Countdown: remaining seconds; at the deadline the box closes and the daemon, which rolls
    /// back on its own, is asked to as well.
    pub(crate) fn displays_tick(&mut self, now: Instant) {
        self.queued_expiry(now);
        let Some(t) = &mut self.displays.trial else { return };
        let Some(deadline) = t.deadline else { return };
        if now < deadline {
            t.remaining = remaining(deadline, now);
            return;
        }
        self.displays.trial = None;
        self.close_keep();
        self.toast("Displays: time's up, rolling back to the previous settings".into(), false, now);
        self.end_trial(false);
    }

    /// A queued profile that waited too long is dropped, with a word.
    pub(super) fn queued_expiry(&mut self, now: Instant) {
        let expired = match self.displays.queued_until {
            Some(until) => now >= until,
            None => false,
        };
        if self.displays.queued_profile.is_some() && expired {
            self.displays.queued_profile = None;
            self.displays.queued_until = None;
            self.toast("Displays: profile not applied (busy)".into(), true, now);
        }
    }
}
