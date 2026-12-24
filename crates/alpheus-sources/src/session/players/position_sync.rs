//! `PositionSync`, a position read from a player at an instant.

use std::time::Instant;

/// A position read from a player at `at`: the popup counts on from it (`position_now`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PositionSync {
    pub at: Instant,
    pub us: u64,
}
