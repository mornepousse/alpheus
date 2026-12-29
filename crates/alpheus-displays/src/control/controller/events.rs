//! The compositor's events and the clock's ticks, turned into what the controller does next.

use super::{Answer, Controller, LOG_NO_ANSWER, MAX_RESENDS, Purpose};
use crate::control::action::DisplayAction;
use crate::control::event::Event;
use crate::control::reply_to::ReplyTo;
use alpheus_common::displays::profiles::Profile;
use alpheus_common::displays::wire::trial_end::TrialEnd;
use std::time::Instant;

impl Controller {
    pub fn on_event(&mut self, e: Event, now: Instant) -> Vec<DisplayAction> {
        // An answer to a configuration no longer in flight (given up by the
        // watchdog, or re-sent since) is not this one's.
        if let Event::Succeeded(g) | Event::Failed(g) | Event::Cancelled(g) | Event::Invalid(g) = e
            && self.flight.as_ref().is_none_or(|f| f.generation != g)
        {
            return Vec::new();
        }
        match e {
            Event::Done(heads) => {
                let ids = self.identities();
                self.heads = heads;
                if self.identities() != ids {
                    self.changed = true;
                    self.auto_retry = None;
                }
                self.stale = None;
                if let Some(f) = &mut self.flight {
                    if f.resend {
                        return self.resend(now);
                    }
                    f.done_since = true;
                    if f.behind {
                        f.behind = false;
                    } else {
                        f.own_done = true;
                    }
                    return Vec::new();
                }
                let mut out = self.check_trial(true, now);
                out.extend(self.settle(true, true, now));
                out
            }
            // Applied: the heads are stale until its `done`.
            Event::Succeeded(_) => self.answer(Answer::Applied, false, now),
            Event::Failed(_) => self.answer(Answer::Refused, true, now),
            Event::Invalid(_) => self.answer(Answer::Invalid, true, now),
            Event::Cancelled(_) => {
                let Some(f) = &mut self.flight else { return Vec::new() };
                if f.resends >= MAX_RESENDS {
                    return self.answer(Answer::Refused, true, now);
                }
                if f.done_since {
                    return self.resend(now);
                }
                f.resend = true;
                Vec::new()
            }
        }
    }

    /// Runs whatever deadline passed. `profiles` is read only when the
    /// debounce ends with the automatic profiles on.
    pub fn tick(&mut self, profiles: &dyn Fn() -> Vec<Profile>, now: Instant) -> Vec<DisplayAction> {
        let mut out = Vec::new();
        if let Some(f) = self.flight.take_if(|f| now >= f.watchdog) {
            out.push(DisplayAction::Log(LOG_NO_ANSWER));
            // Possibly applied: a trial still opens, so it can be reverted.
            if let Purpose::Try { before, asked } = f.purpose {
                out.push(DisplayAction::Reply(ReplyTo::Try, Ok(())));
                out.extend(self.open_trial(before, f.targets, false, f.own_done, now));
                out.extend(self.run_asked(asked, now));
            }
            out.extend(self.settle(false, true, now));
        }
        self.stale.take_if(|s| now >= *s);
        if let Some(t) = self.trial.take_if(|t| now >= t.deadline) {
            self.end(TrialEnd::Reverted);
            out.extend(self.restore(&t, now));
        }
        if self.debounce.take_if(|d| now >= *d).is_some() {
            out.extend(self.evaluate(profiles, now));
        }
        if self.auto_retry.take_if(|r| now >= *r).is_some()
            && !self.busy()
            && !self.changed
            && self.evaluated.as_ref() == Some(&self.identities())
        {
            out.extend(self.evaluate(profiles, now));
        }
        out
    }
}
