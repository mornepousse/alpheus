//! `BatteryInfo`, what the `battery` reply says of a battery that can take a charge limit.

/// What the daemon last read of a battery that can take a charge limit.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BatteryInfo {
    /// The charge thresholds (start, end) in percent; None when none is set.
    pub limit: Option<(u8, u8)>,
    /// The one-shot full charge is on.
    pub one_shot: bool,
    /// The laptop can take the one-shot now (on mains, a limit set).
    pub can_one_shot: bool,
    /// The battery's health in percent, with its charge cycles when known.
    pub health: Option<u8>,
    pub cycles: Option<u32>,
    pub on_mains: Option<bool>,
}
