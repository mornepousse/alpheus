//! Shield mode's model: the state read from the flag file, and its edges.
//!
//! It also holds what the bar and the quick
//! panel read of it.
//!
//! Never: read a clock (the caller passes `now`), start a thread, run a command, write a log line, or
//!   panic.
//! See: docs/features/shield.md, docs/decisions.md ("An unknown Shield state is never read as off")

use crate::shield::run::job::Job;
use crate::shield::run::run_outcome::RunOutcome;
use crate::shield::run::shield_mail::ShieldMail;
use crate::shield::state::edge::Edge;
use crate::shield::state::finish::Finish;
use crate::shield::state::reason::Reason;
use alpheus_config::commands::shield_config::ShieldConfig;
use alpheus_vocab::quick::failed_shown::FAILED_SHOWN;
use alpheus_vocab::shield::shield_view::ShieldView;
use reason::reason_of;
use std::time::Duration;
use std::time::Instant;

pub mod edge;
pub mod finish;
pub mod flag;
pub mod reason;

/// A switch may wait this long for its flag, counted from the command's start: long enough to type
/// a password. It judges the switch only; the command itself is never killed at this deadline (see
/// docs/decisions.md, "A running Shield command is never killed at its deadline").
pub const ACTION_DEADLINE: Duration = Duration::from_secs(60);
/// After an exit 0, the flag has this long to reach its target. The 60 s bound never cuts it short
/// (a command that ended at 58 s still gets all of it).
pub const FLAG_GRACE: Duration = Duration::from_secs(5);

/// A switch or an allow in progress. A switch ends on the flag (or its deadline), an allow on its
/// command's exit.
#[derive(Debug, Clone, Copy)]
struct Attempt {
    kind: AttemptKind,
    /// Its number, given by `take_generation`; the worker's report carries it back.
    generation: u64,
    started: Instant,
    /// The command exited 0: the flag has until then.
    grace_end: Option<Instant>,
    /// The output passed its cap: the command's outcome is unknown, the flag decides.
    capped: bool,
}

/// What an attempt is for: switching to a state, or allowing a device by id.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum AttemptKind {
    Switch(bool),
    Allow(u32),
}

/// The Shield state and its bookkeeping: what the flag last said, the one action slot and the one
/// read slot, and the switch or allow waiting for its end.
#[derive(Debug, Default)]
pub struct Shield {
    state: Option<bool>,
    /// The last state that was not unknown: an edge is a change from this one.
    last_known: Option<bool>,
    /// The action slot: held from a command's start until its worker's `Done`, whatever its attempt's state.
    action_held: bool,
    /// The read slot: held from a listing's start until its worker's `Done`.
    read_held: bool,
    /// The last number given to an attempt (see `Attempt::generation`).
    next_generation: u64,
    attempt: Option<Attempt>,
    /// The name of the device the live allow targets, taken when it began (the listing may be gone by its end).
    allow_name: Option<String>,
    failed_until: Option<Instant>,
    /// The unknown spell already logged.
    unknown_noted: bool,
}

impl Shield {
    pub fn state(&self) -> Option<bool> {
        self.state
    }

    /// A reading of the flag. The first known one seeds (`last_known` empty: no edge); afterwards a known state
    /// turning into the other known state is an edge; unknown in between changes nothing (`on,
    /// unknown, on` is no change, `on, unknown, off` is one).
    pub fn observe(&mut self, now: Option<bool>) -> Option<Edge> {
        self.state = now;
        let now = now?;
        self.unknown_noted = false;
        let edge = match self.last_known {
            Some(before) if before != now => {
                if now {
                    Some(Edge::On)
                } else {
                    Some(Edge::Off)
                }
            }
            _ => None,
        };
        self.last_known = Some(now);
        edge
    }

    /// True once per unknown spell, for the log line.
    pub fn first_unknown(&mut self) -> bool {
        if self.state.is_some() || self.unknown_noted {
            return false;
        }
        self.unknown_noted = true;
        true
    }

    /// A reading of the flag with its consequences: the edge, and the attempt it ends (a switch
    /// succeeds when the flag reaches its target, before or after the command's exit). Any edge
    /// clears a shown `failed`: a late change is announced as any change. `_now` is unused (reason
    /// not recorded).
    pub fn flag(&mut self, state: Option<bool>, _now: Instant) -> (Option<Edge>, Option<Finish>) {
        let edge = self.observe(state);
        if edge.is_some() {
            self.failed_until = None;
        }
        let finish = match (self.attempt, state) {
            (Some(Attempt { kind: AttemptKind::Switch(target), .. }), Some(now_on)) if now_on == target => {
                self.attempt = None;
                Some(Finish::Switched(target))
            }
            _ => None,
        };
        (edge, finish)
    }

    /// Starts a switch toward the other state; None when the state is unknown or a command holds the slot.
    pub fn begin_switch(&mut self, now: Instant) -> Option<(bool, u64)> {
        // `?` ends the function with None when the state is unknown.
        let on = self.state?;
        let target = !on;
        if self.action_held {
            return None;
        }
        let generation = self.take_generation();
        self.action_held = true;
        self.failed_until = None;
        self.attempt = Some(Attempt { kind: AttemptKind::Switch(target), generation, started: now, grace_end: None, capped: false });
        Some((target, generation))
    }

    /// Starts an allow of device `id`, named `name` in the notice: None when a command holds the slot.
    pub fn begin_allow(&mut self, id: u32, name: String, now: Instant) -> Option<u64> {
        if self.action_held {
            return None;
        }
        let generation = self.take_generation();
        self.action_held = true;
        self.allow_name = Some(name);
        self.attempt = Some(Attempt { kind: AttemptKind::Allow(id), generation, started: now, grace_end: None, capped: false });
        Some(generation)
    }

    /// False: a read already runs (the asker joins it).
    pub fn begin_list(&mut self) -> bool {
        if self.read_held {
            return false;
        }
        self.read_held = true;
        true
    }

    /// The next attempt's number: a report carries it back, so one for an attempt that already ended
    /// is told from the live one.
    fn take_generation(&mut self) -> u64 {
        self.next_generation += 1;
        self.next_generation
    }

    /// A command is running (or a setuid helper the deadline cannot kill still is).
    pub fn action_busy(&self) -> bool {
        self.action_held
    }

    /// A switch waits for its flag.
    pub fn switching(&self) -> bool {
        matches!(self.attempt, Some(Attempt { kind: AttemptKind::Switch(_), .. }))
    }

    /// A worker reported back: its slot is free; the result when it is the live attempt's (a report
    /// for an attempt that already ended only frees the slot).
    pub fn done(&mut self, mail: ShieldMail, now: Instant) -> Option<Finish> {
        let ShieldMail::Done { job, generation, outcome, listed } = mail;
        if job == Job::List {
            self.read_held = false;
            return Some(match (outcome, listed) {
                (RunOutcome::Exited(Some(0)), Some(p)) => Finish::Listed(p),
                (outcome, _) => Finish::ListFailed(reason_of(outcome, false)),
            });
        }
        self.action_held = false;
        // A report for an attempt that is no longer the live one only freed the slot, above.
        let attempt = self.attempt?;
        if attempt.generation != generation {
            return None;
        }
        match attempt.kind {
            AttemptKind::Allow(id) => {
                self.attempt = None;
                let name = self.allow_name.take().unwrap_or_else(|| "?".into());
                Some(match outcome {
                    RunOutcome::Exited(Some(0)) => Finish::Allowed(id, name),
                    other => Finish::AllowFailed(id, reason_of(other, false)),
                })
            }
            AttemptKind::Switch(target) => match outcome {
                RunOutcome::Exited(Some(0)) => {
                    self.attempt = Some(Attempt { grace_end: now.checked_add(FLAG_GRACE), ..attempt });
                    None
                }
                RunOutcome::Capped => {
                    // The command ended, outcome unknown: the flag decides until the bound.
                    self.attempt = Some(Attempt { capped: true, ..attempt });
                    None
                }
                other => Some(self.fail_switch(target, reason_of(other, true), now)),
            },
        }
    }

    fn fail_switch(&mut self, target: bool, reason: Reason, now: Instant) -> Finish {
        self.attempt = None;
        self.failed_until = now.checked_add(FAILED_SHOWN);
        Finish::SwitchFailed(target, reason)
    }

    /// When a waiting switch must be judged: the grace's end once the command exited 0 (the bound
    /// does not cut it short: a command that ended at 58 s still gets its 5 s), else the 60 s bound.
    pub fn deadline(&self) -> Option<Instant> {
        let attempt = self.attempt?;
        if !matches!(attempt.kind, AttemptKind::Switch(_)) {
            return None;
        }
        match attempt.grace_end {
            Some(grace_end) => Some(grace_end),
            None => attempt.started.checked_add(ACTION_DEADLINE),
        }
    }

    /// The deadline passed: the switch fails (the slot stays held until its worker reports).
    pub fn expired(&mut self, now: Instant) -> Option<Finish> {
        let attempt = self.attempt?;
        let AttemptKind::Switch(target) = attempt.kind else { return None };
        let deadline = self.deadline()?;
        if now < deadline {
            return None;
        }
        let reason = if attempt.grace_end.is_some() {
            Reason::NoChangeAfter
        } else if attempt.capped {
            Reason::OutputTooLong
        } else {
            Reason::NoChangeIn60
        };
        Some(self.fail_switch(target, reason, now))
    }

    /// Clears a `failed` whose 4 s ended; true when it did.
    pub fn due(&mut self, now: Instant) -> bool {
        if let Some(until) = self.failed_until
            && now >= until
        {
            self.failed_until = None;
            return true;
        }
        false
    }

    /// What the bar and the panel read at `now`; a `failed` whose time has passed is not shown.
    pub fn view(&self, config: &ShieldConfig, now: Instant) -> ShieldView {
        let failed_until = match self.failed_until {
            Some(until) if until > now => Some(until),
            _ => None,
        };
        ShieldView {
            state: self.state,
            switching: self.switching(),
            failed_until,
            can_list: !config.blocked_argv().is_empty(),
            can_allow: !config.allow.is_empty(),
        }
    }
}
