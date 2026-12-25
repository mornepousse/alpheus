//! `Controller`, the state machine of the outputs.
//! It holds the one configuration in flight and its answer, the debounce and the
//! deadlines. Its trial is `trial.rs`, what it does by itself `auto.rs`.

mod auto;
mod events;
mod flight;
mod kept;
mod place;
mod request;
mod trial;

use crate::model::head::Head;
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

    /// The heads of the last `done`.
    pub fn heads(&self) -> &[Head] {
        &self.heads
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
}

#[cfg(test)]
mod tests;
