//! `ChargeLimit`, UPower's charge limit of the laptop's battery, with its health.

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
