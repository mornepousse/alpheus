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
    /// Instantaneous laptop power draw/charge rate in tenths of a watt (`124` = `12.4 W`);
    /// None when zero, absent, or there is no laptop battery.
    pub rate_dw: Option<u16>,
    /// Estimated seconds until empty (while discharging) or full (while charging); None when
    /// under a minute, absent, or in another charge state.
    pub time_left_s: Option<u32>,
}
