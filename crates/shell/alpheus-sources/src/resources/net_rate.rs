//! `NetRate`, the network throughput since the previous reading.

/// Network throughput since the previous reading, bytes per second.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct NetRate {
    pub down: u64,
    pub up: u64,
}
