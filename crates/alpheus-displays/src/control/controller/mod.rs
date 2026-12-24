//! `Controller`, the state machine of the outputs: the one configuration in flight and its answer, the debounce and the
//! deadlines. Its trial is `trial.rs`, what it does by itself `auto.rs`.

mod auto;
mod place;
mod trial;

use self::place::{assign, now_target, place};
use super::action::Action;
use super::event::Event;
use super::reply_to::ReplyTo;
use crate::model::head::Head;
use crate::model::target::{NO_SCREEN, Target, is_noop, targets};
use alpheus_common::displays::profiles::Profile;
use alpheus_common::displays::step::Step;
use alpheus_common::displays::wire::trial_end::TrialEnd;
use alpheus_common::displays::wire::trial_state::TrialState;
use std::time::{Duration, Instant};

/// Quiet time after the last `done` that changed the screens.
pub const DEBOUNCE: Duration = Duration::from_millis(500);
/// How long a configuration waits for the compositor's answer.
pub const WATCHDOG: Duration = Duration::from_secs(5);
/// How long a trial waits for Keep before reverting.
pub const TRIAL: Duration = Duration::from_secs(15);

const LOG_REFUSED: &str = "displays: configuration refused by the compositor";
const LOG_NO_ANSWER: &str = "displays: no answer from the compositor";
const LOG_NO_PROFILE: &str = "displays: no profile for these screens";
const LOG_TOO_MANY: &str = "displays: profile not re-applied (too many changes)";
const LOG_TWINS: &str = "displays: two screens look the same";
const LOG_LOWERED: &str = "displays: lowered a DisplayLink screen to 120 Hz";
const BUSY: &str = "another change is in progress";
const REFUSED: &str = "the compositor refused this configuration";
const LOG_INVALID: &str = "displays: configuration not sent (invalid)";
const INVALID: &str = "configuration not sent (invalid)";
/// `cancelled` answers re-sent before giving up.
const MAX_RESENDS: u8 = 3;
/// Automatic applies for one set of screens within `AUTO_WINDOW`, at most (a dock reconnecting
/// in a loop must not modeset forever).
const MAX_AUTO_APPLIES: usize = 3;
const AUTO_WINDOW: Duration = Duration::from_secs(60);
/// Applies and skip lines remembered, at most (each needs a debounce: a handful a minute).
const MAX_AUTO_HISTORY: usize = 32;

/// Why a configuration was sent: what its answer leads to.
enum Purpose {
    /// The profile applied on hotplug.
    Auto { profile: String },
    /// The DisplayLink 120 Hz rule.
    Cap,
    /// A trial asked by the TUI; `before` is what to restore. `asked`: a keep or a revert
    /// received while it flies, run as soon as its trial opens (a revert wins).
    Try { before: Vec<Kept>, asked: Option<TrialEnd> },
    /// The end of a trial, restoring the state from before.
    Revert,
}

/// A target remembered with its screen, to be re-sent or restored on
/// whichever connector that screen is on by then.
#[derive(Debug, Clone)]
struct Kept {
    identity: String,
    /// The connector it was on: breaks ties between twins.
    name: String,
    /// The mode its index named (width, height, mHz); `None` for `KEEP`.
    mode: Option<(i32, i32, i32)>,
    state: Option<(usize, i32, i32, f64, u8)>,
}

/// How a configuration in flight ended.
#[derive(Clone, Copy, PartialEq)]
enum Answer {
    Applied,
    Refused,
    /// Never sent: it could not be built.
    Invalid,
}

/// The one configuration waiting for the compositor's answer.
struct Flight {
    /// The generation its `Send` and its answers carry.
    generation: u64,
    purpose: Purpose,
    targets: Vec<Kept>,
    watchdog: Instant,
    resends: u8,
    /// A `done` arrived since it was sent (a `cancelled` after it is about those heads).
    done_since: bool,
    /// Sent while the heads were stale: the next `done` reports the earlier change, not this one.
    behind: bool,
    /// A `done` that may report this configuration arrived (not the one it was behind).
    own_done: bool,
    /// `cancelled`: send it again on the next `done`.
    resend: bool,
    /// A configuration went to the compositor (not a no-op answered at once).
    sent: bool,
}

struct Trial {
    before: Vec<Kept>,
    applied: Vec<Kept>,
    deadline: Instant,
    /// The compositor said `succeeded` (not the watchdog).
    confirmed: bool,
    /// `applied` is what a `done` after the answer reported (the compositor
    /// may round a scale or a rate): only later `done`s are judged.
    adopted: bool,
}

pub struct Controller {
    auto: bool,
    heads: Vec<Head>,
    /// Identity set (sorted) of the last evaluation; `None` before the first.
    evaluated: Option<Vec<String>>,
    /// A `done` changed the identity set since the last evaluation (a screen
    /// that left and came back inside the debounce still counts).
    changed: bool,
    debounce: Option<Instant>,
    /// Heads the cap already lowered for this identity set (connectors).
    lowered: Vec<String>,
    flight: Option<Flight>,
    /// The last generation sent.
    generation: u64,
    /// After a `succeeded`, until its `done` (at most the watchdog): the
    /// heads predate that change, so no try is taken.
    stale: Option<Instant>,
    trial: Option<Trial>,
    /// How the last trial ended, until `trial_state` reports it.
    ended: Option<TrialEnd>,
    /// A try was sent since the controller started.
    trial_seen: bool,
    /// The automatic applies sent in the last `AUTO_WINDOW` (identity set, when).
    auto_applies: Vec<(Vec<String>, Instant)>,
    /// The skip lines logged in the last `AUTO_WINDOW` (identity set, when).
    auto_skips: Vec<(Vec<String>, Instant)>,
    /// A profile skipped by the limit: evaluated again when the window of its set's oldest apply
    /// ends, if the set is unchanged and nothing flies. Not `debounce` (a send clears that).
    auto_retry: Option<Instant>,
}

impl Controller {
    /// The control center turned the automatic profiles on or off: the next hotplug is judged with
    /// it; nothing is armed or sent now.
    pub fn set_auto(&mut self, auto: bool) {
        self.auto = auto;
    }

    pub fn new(auto: bool) -> Self {
        Controller {
            auto,
            heads: Vec::new(),
            evaluated: None,
            changed: false,
            debounce: None,
            lowered: Vec::new(),
            flight: None,
            generation: 0,
            stale: None,
            trial: None,
            ended: None,
            trial_seen: false,
            auto_applies: Vec::new(),
            auto_skips: Vec::new(),
            auto_retry: None,
        }
    }

    /// The generation of the configuration waiting for its answer, if any.
    pub fn in_flight(&self) -> Option<u64> {
        self.flight.as_ref().map(|f| f.generation)
    }

    /// Whether a try was ever sent by this controller (since the daemon started).
    pub fn trial_seen(&self) -> bool {
        self.trial_seen
    }

    /// The daemon stops: the state from before a trial, open or flying, is sent back (sent even
    /// when the heads still show it: the try may land yet). Its answer is not waited for.
    pub fn shutdown(&mut self, now: Instant) -> Vec<Action> {
        let before = match (self.trial.take(), self.flight.take_if(|f| matches!(f.purpose, Purpose::Try { .. }))) {
            (Some(t), _) => t.before,
            (None, Some(Flight { purpose: Purpose::Try { before, .. }, .. })) => before,
            _ => return Vec::new(),
        };
        let targets = self.placed(&before);
        self.send_as(targets, Purpose::Revert, true, 0, now + WATCHDOG, now)
    }

    /// The heads of the last `done`.
    pub fn heads(&self) -> &[Head] {
        &self.heads
    }

    pub fn on_event(&mut self, e: Event, now: Instant) -> Vec<Action> {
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

    /// Starts a trial of `steps`. `Err` answers at once; with `Ok`, the
    /// answer comes as a `Reply(Try, ..)` action, now or later.
    pub fn try_(&mut self, steps: &[Step], now: Instant) -> Result<Vec<Action>, &'static str> {
        if self.busy() || self.stale.is_some() {
            return Err(BUSY);
        }
        let ok = vec![Action::Reply(ReplyTo::Try, Ok(()))];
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

    pub fn keep(&mut self, now: Instant) -> Vec<Action> {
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

    pub fn revert(&mut self, now: Instant) -> Vec<Action> {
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

    /// Runs whatever deadline passed. `profiles` is read only when the
    /// debounce ends with the automatic profiles on.
    pub fn tick(&mut self, profiles: &dyn Fn() -> Vec<Profile>, now: Instant) -> Vec<Action> {
        let mut out = Vec::new();
        if let Some(f) = self.flight.take_if(|f| now >= f.watchdog) {
            out.push(Action::Log(LOG_NO_ANSWER));
            // Possibly applied: a trial still opens, so it can be reverted.
            if let Purpose::Try { before, asked } = f.purpose {
                out.push(Action::Reply(ReplyTo::Try, Ok(())));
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

    /// The earliest deadline armed: watchdog, the wait for a `done`, trial,
    /// debounce or the retry of a skipped profile.
    pub fn next_deadline(&self) -> Option<Instant> {
        [self.flight.as_ref().map(|f| f.watchdog), self.stale, self.trial.as_ref().map(|t| t.deadline), self.debounce, self.auto_retry]
            .into_iter()
            .flatten()
            .min()
    }

    /// The trial for the TUI; an end is reported once, after the compositor showed it: while a
    /// configuration flies or the heads predate its answer, Busy (the end kept).
    pub fn trial_state(&mut self, now: Instant) -> TrialState {
        if let Some(t) = &self.trial {
            let left = t.deadline.saturating_duration_since(now).as_millis().div_ceil(1000);
            return TrialState::Open { seconds_left: left as u32 };
        }
        if self.flight.is_some() || self.stale.is_some() {
            return TrialState::Busy;
        }
        self.ended.take().map_or(TrialState::None, TrialState::Ended)
    }

    fn busy(&self) -> bool {
        self.flight.is_some() || self.trial.is_some()
    }

    fn identities(&self) -> Vec<String> {
        let mut ids: Vec<String> = self.heads.iter().map(Head::identity).collect();
        ids.sort();
        ids
    }

    /// Every head as it is now.
    fn current(&self) -> Vec<Target> {
        self.heads.iter().map(now_target).collect()
    }

    /// `targets` (named after the current heads) with their screens.
    fn remember(&self, targets: Vec<Target>) -> Vec<Kept> {
        targets
            .into_iter()
            .filter_map(|t| {
                let h = self.heads.iter().find(|h| h.name == t.name)?;
                let mode = t.state.and_then(|s| h.modes.get(s.0)).map(|m| (m.width, m.height, m.mhz));
                Some(Kept { identity: h.identity(), name: t.name, mode, state: t.state })
            })
            .collect()
    }

    /// `kept` on the heads there are now: each screen where it now is, its
    /// mode found again by size and rate; a screen gone is dropped and a
    /// head nothing names (or whose mode is gone) stays as it is.
    fn placed(&self, kept: &[Kept]) -> Vec<Target> {
        let on = assign(&self.heads, kept);
        self.heads.iter().zip(on).map(|(h, k)| k.and_then(|k| place(h, k)).unwrap_or_else(|| now_target(h))).collect()
    }

    /// A screen of `kept` is on no head any more.
    fn lost(&self, kept: &[Kept]) -> bool {
        assign(&self.heads, kept).iter().flatten().count() < kept.len()
    }

    /// Whether the screens named in `kept` are in that state.
    fn shows(&self, kept: &[Kept]) -> bool {
        let on = assign(&self.heads, kept);
        on.iter().flatten().count() == kept.len()
            && self
                .heads
                .iter()
                .zip(on)
                .all(|(h, k)| k.is_none_or(|k| place(h, k).is_some_and(|t| is_noop(std::slice::from_ref(h), std::slice::from_ref(&t)))))
    }

    fn end(&mut self, how: TrialEnd) {
        self.ended = Some(how);
        // A user's change: the cap may lower a restored mode once more.
        self.lowered.clear();
    }

    /// Sends `targets`, or succeeds at once when they change nothing.
    fn send(&mut self, targets: Vec<Target>, purpose: Purpose, resends: u8, watchdog: Instant, now: Instant) -> Vec<Action> {
        self.send_as(targets, purpose, false, resends, watchdog, now)
    }

    /// `send`; with `force`, sent even when the heads already show it.
    fn send_as(
        &mut self,
        targets: Vec<Target>,
        purpose: Purpose,
        force: bool,
        resends: u8,
        watchdog: Instant,
        now: Instant,
    ) -> Vec<Action> {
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
            vec![Action::Send(self.generation, targets.clone())]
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
    fn resend(&mut self, now: Instant) -> Vec<Action> {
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
    fn answer(&mut self, answer: Answer, fresh: bool, now: Instant) -> Vec<Action> {
        let Some(f) = self.flight.take() else { return Vec::new() };
        let mut out = Vec::new();
        let ok = answer == Answer::Applied;
        let mut announced = None;
        let (log, reply) = if answer == Answer::Invalid { (LOG_INVALID, INVALID) } else { (LOG_REFUSED, REFUSED) };
        if !ok {
            out.push(Action::Log(log));
        }
        if ok && !fresh && !f.own_done {
            self.stale = Some(now + WATCHDOG);
        }
        match f.purpose {
            Purpose::Try { before, asked } if ok => {
                out.push(Action::Reply(ReplyTo::Try, Ok(())));
                out.extend(self.open_trial(before, f.targets, true, f.own_done, now));
                out.extend(self.run_asked(asked, now));
            }
            Purpose::Try { .. } => out.push(Action::Reply(ReplyTo::Try, Err(reply))),
            // The screens did not come back: the TUI must not say they did.
            Purpose::Revert if !ok => self.ended = Some(TrialEnd::Refused),
            Purpose::Auto { profile } if ok && f.sent => announced = Some(profile),
            _ => {}
        }
        out.extend(self.settle(false, fresh || f.own_done, now));
        out.extend(announced.map(Action::ProfileApplied));
        out
    }

    /// Once nothing is in flight and no trial is open: a changed identity
    /// set (re)arms the debounce (only a `done` pushes it back), an
    /// unchanged one runs the cap (when `cap`: the heads are current).
    fn settle(&mut self, from_done: bool, cap: bool, now: Instant) -> Vec<Action> {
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

#[cfg(test)]
mod tests;
