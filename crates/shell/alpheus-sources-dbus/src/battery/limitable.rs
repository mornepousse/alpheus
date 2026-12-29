//! `Limitable`, UPower's owner and the batteries whose charge it can limit.

/// What the keeper needs beside the published state (never published, never logged).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Limitable {
    pub owner: String,
    /// (object path, `ChargeThresholdEnabled`), path order.
    pub batteries: Vec<(String, bool)>,
}
