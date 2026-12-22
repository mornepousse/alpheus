//! The battery as the bar paints it: what UPower said of the laptop and its peripherals.
//!
//! See: docs/features/bar.md

/// The `md-battery` glyph: a full battery, the chip's "down" glyph and the quick panel's row.
pub const BATTERY_FULL: char = '\u{f0079}'; // md-battery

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
