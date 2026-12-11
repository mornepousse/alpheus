//! The battery: what UPower says of the laptop and its peripherals.

mod alert;
mod app;
mod bus;
mod charge;
mod chip;
mod config;
mod panel;

pub(crate) use alert::{BatteryAlerts, alerts_wanted, incoming as alert_notification};
#[cfg(test)]
pub(crate) use bus::DISPLAY_DEVICE;
pub use bus::Limitable;
pub(crate) use bus::{PATH as UPOWER_PATH, activate_if_absent, read_limitable};
pub use charge::{ChargeAct, DbusChargeAct};
pub(crate) use charge::{Charging, Keeper, tap_for};
pub(crate) use chip::{BATTERY_FULL, charge_style, chip, tooltip};
pub use config::{BatteryConfig, BatteryVisibility};
pub(crate) use panel::{BatteryDetail, draw_row, shows as row_shows};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Charge {
    Charging,
    Discharging,
    Full,
    /// Plugged in, not charging (charge threshold reached).
    PendingCharge,
    Unknown,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Battery {
    pub percent: u8,
    pub charge: Charge,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PeripheralKind {
    Mouse,
    Keyboard,
    Headset,
    Gamepad,
    Other,
}

/// A device with its own battery known to UPower (a mouse on its receiver…).
/// Some peripherals (Logitech's HID++ receivers among them) only report a
/// coarse `BatteryLevel` — their `Percentage` is not to be trusted ("should
/// be ignored", UPower's own words) — so the charge is one or the other,
/// never both (2026-10-05).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Peripheral {
    pub kind: PeripheralKind,
    pub name: String,
    /// A real, numeric reading: shown always, red below `LOW`.
    /// `None`: only a coarse level is known — hidden unless `low`.
    pub percent: Option<u8>,
    /// The coarse level is Low or Critical: shown as the bare icon in the
    /// error tint, no number. Meaningless when `percent` is `Some`.
    pub low: bool,
}

/// UPower's charge limit of the laptop's real battery, with its health (docs/features/quick-settings.md).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct ChargeLimit {
    /// Every present battery UPower can limit has `ChargeThresholdEnabled`.
    pub limited: bool,
    /// The first limitable battery's thresholds (path order); None: unknown.
    pub start: Option<u8>,
    pub end: Option<u8>,
    /// Its `Capacity`, rounded; None when 0 or absent.
    pub health: Option<u8>,
    /// Its `ChargeCycles`; None when negative or absent.
    pub cycles: Option<u32>,
    /// The one-shot full charge is on: set by the D-Bus thread's keeper only (`messages`), never by a read.
    pub one_shot: bool,
}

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
