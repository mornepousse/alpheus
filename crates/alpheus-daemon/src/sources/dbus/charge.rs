//! The charge limit's rules, pure: when alpheus asks UPower to turn a battery's limit on or off.
//! `Keeper` holds the key, the one-shot flag and the call in flight; the D-Bus session feeds it
//! the readings and the panel's asks and sends what it answers (`charge_act.rs`). No clock, no
//! thread, no bus: nothing here can wake anything.
//!
//! Never:
//! - answer anything with the key unset (`unset_never_sends_whatever_happens`);
//! - retry: the start rule fires once per UPower owner, a refused call clears the one-shot and is
//!   not sent again (`a_refused_start_rule_is_not_retried`, `a_refused_full_charge_clears_the_flag_and_is_not_retried`);
//! - queue an ask: while a call is in flight a second ask is dropped (`an_ask_in_flight_is_dropped`);
//! - count the display device's state as an unplug: only the line power's `Online`
//!   (`pending_on_mains_is_not_an_unplug`);
//! - panic (`the_charge_limit_d_bus_files_have_no_panicking_path`).
//!
//! See: docs/superpowers/specs/2026-12-07-charge-limit-design.md ("The one-shot full charge").

use super::upower::Limitable;

#[derive(Debug)]
pub struct Keeper {
    key: Option<bool>,
    one_shot: bool,
    owner: Option<String>,
    /// The start rule has run for this owner.
    settled: bool,
    /// The value of the call in flight.
    in_flight: Option<bool>,
}

impl Keeper {
    pub fn new(key: Option<bool>) -> Keeper {
        Keeper { key, one_shot: false, owner: None, settled: false, in_flight: None }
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
                return self.send(false);
            }
        } else if self.one_shot {
            self.one_shot = false;
            return self.send(true);
        }
        None
    }

    /// The answer to the call in flight (`ok`: every battery answered without error).
    pub fn answered(&mut self, ok: bool) {
        if self.in_flight.take() == Some(false) && !ok {
            self.one_shot = false;
        }
    }

    pub fn one_shot(&self) -> bool {
        self.one_shot
    }

    pub fn in_flight(&self) -> bool {
        self.in_flight.is_some()
    }

    fn send(&mut self, v: bool) -> Option<bool> {
        self.in_flight = Some(v);
        Some(v)
    }
}

#[cfg(test)]
mod tests;
