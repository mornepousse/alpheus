//! `CaptureLimits`, what a capture reads at most and for how long.

use std::time::Duration;

/// What `capture` reads at most, and for how long.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CaptureLimits {
    /// Counted from the spawn: past it, the command's group is killed.
    pub deadline: Duration,
    /// Bytes of standard output kept at most; one more and reading stops.
    pub max_bytes: usize,
    /// Lines kept at most; anything after the last of them and reading stops.
    pub max_lines: usize,
}
