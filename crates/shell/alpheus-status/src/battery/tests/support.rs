//! What the tests of the battery alerts share: readings and the alert expected.

use crate::battery::alert::Alert;
use alpheus_vocab::power::battery::Battery;
use alpheus_vocab::power::charge::Charge;

#[expect(clippy::unnecessary_wraps, reason = "a fixture for the `Option` field the tests compare")]
pub(super) fn at(p: u8, charge: Charge) -> Option<Battery> {
    Some(Battery { percent: p, charge })
}

pub(super) fn d(p: u8) -> Option<Battery> {
    at(p, Charge::Discharging)
}

pub(super) fn c(p: u8) -> Option<Battery> {
    at(p, Charge::Charging)
}

#[expect(clippy::unnecessary_wraps, reason = "a fixture for the `Option` field the tests compare")]
pub(super) fn alert(threshold: u8, percent: u8, critical: bool) -> Option<Alert> {
    Some(Alert::new(threshold, percent, critical))
}
