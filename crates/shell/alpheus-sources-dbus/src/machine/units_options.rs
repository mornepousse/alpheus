//! `UnitsOptions`, how a session follows the failed-units count.

use crate::machine::units::PIGGYBACK;

use std::time::Duration;

/// What the session is told about the count (`[failed]`; tests pass a short interval).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct UnitsOptions {
    /// Call `Subscribe` once per owner so that systemd sends the change at once (`[failed]
    /// subscribe`, on by default).
    pub subscribe: bool,
    /// The piggyback interval.
    pub piggyback: Duration,
}

impl Default for UnitsOptions {
    fn default() -> Self {
        UnitsOptions { subscribe: true, piggyback: PIGGYBACK }
    }
}
