//! `Effect`, what a step asks of the program, beyond the bus.

use std::time::Instant;

/// What a step asks of the program, beyond the bus.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Effect {
    Show,
    Update,
    Hide,
    /// The asked card's deadline, at this instant.
    Arm(Instant),
    Disarm,
    /// The queue is empty: arm the idle exit.
    Idle,
    /// A caller began: cancel the idle exit.
    Busy,
}
