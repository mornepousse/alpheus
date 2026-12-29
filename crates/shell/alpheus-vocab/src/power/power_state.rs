//! `PowerState`, what UPower said of the laptop and its peripherals.

use super::battery::Battery;
use super::charge_limit::ChargeLimit;
use super::peripheral::Peripheral;

/// `laptop: None` and no peripheral: nothing to show (a desktop, or no UPower).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct PowerState {
    pub laptop: Option<Battery>,
    pub peripherals: Vec<Peripheral>,
    /// None: no present battery with `ChargeThresholdSupported = true`.
    pub limit: Option<ChargeLimit>,
    /// Any line power device `Online`; None: no line power device.
    pub on_mains: Option<bool>,
}
