//! `Airplane`, what the airplane mode row shows.

/// What the airplane mode row shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Airplane {
    /// Every radio rfkill can switch is soft-blocked.
    On,
    Off,
    /// Every radio is held off by a kill switch: nothing to switch.
    HardBlocked,
}
