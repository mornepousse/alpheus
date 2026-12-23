//! One low-battery alert, as `BatteryAlerts` gives it: plain data behind accessors.

/// One alert: the threshold crossed, the percentage seen, and whether it is the lowest threshold.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Alert {
    threshold: u8,
    percent: u8,
    critical: bool,
}

impl Alert {
    pub(super) fn new(threshold: u8, percent: u8, critical: bool) -> Alert {
        Alert { threshold, percent, critical }
    }

    /// The threshold crossed.
    pub fn threshold(&self) -> u8 {
        self.threshold
    }

    /// The percentage seen when it was crossed.
    pub fn percent(&self) -> u8 {
        self.percent
    }

    /// Whether the threshold is the lowest one.
    pub(super) fn critical(&self) -> bool {
        self.critical
    }
}
