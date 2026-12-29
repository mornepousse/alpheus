//! `Charging`, the keeper and its acting connection as one session drives them.

use crate::battery::charge::Keeper;
use crate::battery::charge::act::charge_act::ChargeAct;

use crate::battery::limitable::Limitable;
use crate::session::taps::charge_tap::ChargeTap;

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
    /// Takes the answer of a call in flight and logs `battery: charge limit refused` when it is an
    /// error. True when there was one: the caller reads the battery again before `turn`.
    pub fn take_answer(&mut self) -> bool {
        let log = self.log;
        if self.keeper.in_flight()
            && let Some(answer) = self.act.answer()
        {
            if answer.is_err() {
                log("battery: charge limit refused");
            }
            self.keeper.answered(answer.is_ok());
            return true;
        }
        false
    }

    /// The session's one hook, after a battery read and on every poke: the tap's ask, then the
    /// keeper's reading; sends at most one call. Returns the one-shot flag for the caller to stamp.
    pub fn turn(&mut self, l: Option<&Limitable>, on_mains: Option<bool>) -> bool {
        let log = self.log;
        if self.keeper.owner(l.map(|l| l.owner.as_str())) {
            self.act.close();
        }
        let asked = self.tap.asked_since(&mut self.seen).and_then(|full| self.keeper.asked(full, l, on_mains));
        if let (Some(enable), Some(l)) = (asked.or_else(|| self.keeper.reading(l, on_mains)), l) {
            let paths: Vec<String> = l.batteries.iter().map(|b| b.0.clone()).collect();
            if self.act.send(&l.owner, &paths, enable).is_err() {
                log("battery: charge limit refused");
                self.keeper.answered(false);
            }
        }
        self.keeper.one_shot()
    }
}
