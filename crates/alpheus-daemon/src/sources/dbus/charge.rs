//! The charge limit's rules, pure: when alpheus asks UPower to turn a battery's limit on or off.
//! `Keeper` holds the key, the one-shot flag and the call in flight; the D-Bus session feeds it
//! the readings and the panel's asks and sends what it answers (`charge_act.rs`). No clock, no
//! thread, no bus: nothing here can wake anything.
//!
//! Never:
//! - answer anything with the key unset (`unset_never_sends_whatever_happens`);
//! - retry more than once: the start rule fires once per UPower owner, a refused call clears the
//!   one-shot; only a refused `true` (the limit left off) earns ONE more `true`, at a later reading
//!   on battery, never the answer's own re-read; that try refused, nothing more until a call goes
//!   through or a new owner (`a_refused_start_rule_is_retried_once_off_mains`,
//!   `the_retry_is_spent_until_a_call_goes_through_or_a_new_owner`, `a_refused_false_is_never_retried`,
//!   `a_refused_full_charge_clears_the_flag_and_is_not_retried`);
//! - queue an ask: while a call is in flight a second ask is dropped (`an_ask_in_flight_is_dropped`);
//! - count the display device's state as an unplug: only the line power's `Online`
//!   (`pending_on_mains_is_not_an_unplug`);
//! - panic (`the_charge_limit_d_bus_files_have_no_panicking_path`).
//!
//! See: docs/decisions.md ("The charge limit goes through UPower, and alpheus reasserts it at start").

use super::charge_act::ChargeAct;
use super::session::read;
use super::tap::ChargeTap;
use super::{Bus, Domain, DomainLog, SystemState};
use crate::features::battery::Limitable;
use std::io;
use std::sync::Arc;

#[derive(Debug)]
pub struct Keeper {
    key: Option<bool>,
    one_shot: bool,
    owner: Option<String>,
    /// The start rule has run for this owner.
    settled: bool,
    /// The value of the call in flight.
    in_flight: Option<bool>,
    /// The one retry of a refused `true`.
    retry: Retry,
}

/// A refused `true` leaves the limit off, the one harm the rules must not leave for good (polkit
/// may refuse at resume, before the session is active again): one more `true` at a later reading
/// on battery. See docs/decisions.md ("The charge limit goes through UPower, ...").
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Retry {
    /// Nothing refused, or the last call went through.
    Idle,
    /// Just refused: the next reading is the answer's own re-read (`Charging::turn`), skipped.
    Refused,
    /// The next reading on battery with the limit still off sends `true` once.
    Armed,
    /// Tried and refused again: nothing until a call goes through or a new owner.
    Spent,
}

impl Keeper {
    pub fn new(key: Option<bool>) -> Keeper {
        Keeper { key, one_shot: false, owner: None, settled: false, in_flight: None, retry: Retry::Idle }
    }

    /// UPower's owner as last read (None: gone). True when it changed: the call in flight is dropped,
    /// the one-shot forgotten and the start rule armed again.
    pub fn owner(&mut self, owner: Option<&str>) -> bool {
        if self.owner.as_deref() == owner {
            return false;
        }
        self.owner = owner.map(str::to_string);
        self.settled = false;
        self.one_shot = false;
        self.in_flight = None;
        self.retry = Retry::Idle;
        true
    }

    /// After a battery read: the value to send to every limitable battery now, if any.
    pub fn reading(&mut self, l: Option<&Limitable>, on_mains: Option<bool>) -> Option<bool> {
        let key = self.key?;
        let l = l?;
        if self.in_flight.is_some() {
            return None;
        }
        let all_on = l.batteries.iter().all(|b| b.1);
        match self.retry {
            Retry::Refused => self.retry = Retry::Armed,
            Retry::Armed if all_on => self.retry = Retry::Idle,
            Retry::Armed if on_mains == Some(false) => {
                self.retry = Retry::Spent;
                return self.send(true);
            }
            _ => {}
        }
        if self.one_shot && all_on {
            // Someone else turned the limit back on: nothing to restore.
            self.one_shot = false;
        }
        if self.one_shot && on_mains == Some(false) {
            self.one_shot = false;
            return self.send(true);
        }
        if !self.settled {
            self.settled = true;
            if l.batteries.iter().any(|b| b.1 != key) {
                return self.send(key);
            }
        }
        None
    }

    /// The panel's ask (`ChargeTap`): `true` the one-shot, `false` the limit back.
    pub fn asked(&mut self, full: bool, l: Option<&Limitable>, on_mains: Option<bool>) -> Option<bool> {
        if self.key.is_none() || self.in_flight.is_some() {
            return None;
        }
        if full {
            let l = l?;
            if self.key == Some(true) && !self.one_shot && on_mains == Some(true) && l.batteries.iter().all(|b| b.1) {
                self.one_shot = true;
                return self.send_asked(false);
            }
        } else if self.one_shot {
            self.one_shot = false;
            return self.send_asked(true);
        }
        None
    }

    /// The answer to the call in flight (`ok`: every battery answered without error).
    pub fn answered(&mut self, ok: bool) {
        let sent = self.in_flight.take();
        if sent == Some(false) && !ok {
            self.one_shot = false;
        }
        self.retry = match (ok, sent, self.retry) {
            (true, ..) => Retry::Idle,
            // The retry itself refused stays spent; a refused `false` leaves no limit off.
            (false, Some(true), r) if r != Retry::Spent => Retry::Refused,
            (false, _, r) => r,
        };
    }

    pub fn one_shot(&self) -> bool {
        self.one_shot
    }

    pub fn in_flight(&self) -> bool {
        self.in_flight.is_some()
    }

    /// A panel ask that sends settles the start rule: it already acted on the limit this turn, and
    /// the next reading must not undo it.
    fn send_asked(&mut self, v: bool) -> Option<bool> {
        self.settled = true;
        self.send(v)
    }

    fn send(&mut self, v: bool) -> Option<bool> {
        self.in_flight = Some(v);
        Some(v)
    }
}

/// The panel's word to the keeper: only with the key on `true` (the one-shot button needs it) and
/// the panel enabled; nothing is made otherwise. A failure is logged as an error word.
pub fn tap_for(key: Option<bool>, quick: bool) -> Option<Arc<ChargeTap>> {
    if key != Some(true) || !quick {
        return None;
    }
    match ChargeTap::new() {
        Ok(t) => Some(Arc::new(t)),
        Err(e) => {
            crate::log::write(&format!("battery: no charge tap ({word})", word = crate::log::error_word(&e)));
            None
        }
    }
}

/// The session's side of the keeper: what it needs to act on the bus's readings.
pub struct Charging<'a> {
    pub keeper: Keeper,
    pub act: &'a mut dyn ChargeAct,
    pub tap: &'a ChargeTap,
    /// The panel's asks already read (`ChargeTap::asked_since`).
    pub seen: u64,
    /// Where a log line goes (the tests' own).
    pub log: fn(&str),
}

impl Charging<'_> {
    /// The session's one hook, after a battery read and on every poke. Takes an answer (logs
    /// `battery: charge limit refused` when it is an error, then reads the battery domain once more),
    /// then the tap's ask, then the keeper's reading; sends at most one call; stamps
    /// `s.charge_one_shot`. Err: the battery re-read failed (the caller publishes first).
    pub fn turn(&mut self, bus: &mut dyn Bus, s: &mut SystemState, log_state: &mut DomainLog) -> io::Result<()> {
        let log = self.log;
        let mut reread = Ok(());
        if self.keeper.in_flight()
            && let Some(answer) = self.act.answer()
        {
            if answer.is_err() {
                log("battery: charge limit refused");
            }
            self.keeper.answered(answer.is_ok());
            reread = read(bus, Domain::Battery, s, log_state);
        }
        let l = s.charge.as_ref();
        if self.keeper.owner(l.map(|l| l.owner.as_str())) {
            self.act.close();
        }
        let on_mains = s.battery.as_ref().and_then(|b| b.on_mains);
        let asked = self.tap.asked_since(&mut self.seen).and_then(|full| self.keeper.asked(full, l, on_mains));
        if let (Some(enable), Some(l)) = (asked.or_else(|| self.keeper.reading(l, on_mains)), l) {
            let paths: Vec<String> = l.batteries.iter().map(|b| b.0.clone()).collect();
            if self.act.send(&l.owner, &paths, enable).is_err() {
                log("battery: charge limit refused");
                self.keeper.answered(false);
            }
        }
        s.charge_one_shot = self.keeper.one_shot();
        reread
    }
}

#[cfg(test)]
mod session_tests;
#[cfg(test)]
mod tests;
