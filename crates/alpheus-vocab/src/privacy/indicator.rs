//! One privacy indicator: the apps holding a device.
//!
//! See: docs/features/privacy.md

/// App names kept per indicator, at most.
pub const MAX_NAMES: usize = 8;

/// One indicator: the apps holding the device, and whether a holder has no name.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Indicator {
    /// Sorted, without duplicates, at most `MAX_NAMES`.
    pub names: Vec<String>,
    pub unnamed: bool,
}

impl Indicator {
    pub fn active(&self) -> bool {
        !self.names.is_empty() || self.unnamed
    }
}
