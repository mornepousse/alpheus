//! `Failed`, the failed units of the two managers, and their total.

/// The failed units of each manager: None when that count is unknown (a source that is down is not
/// a state).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Failed {
    /// The system manager's, from the system bus.
    pub system: Option<u32>,
    /// The user manager's, from the session bus.
    pub user: Option<u32>,
}

/// The system count plus the user count, each when known; None when neither is known.
///
/// A count never known is left out of the sum, and nothing is drawn while neither has ever been
/// known. See docs/decisions.md,
/// "A source that is down is not a state".
pub fn failed_total(f: &Failed) -> Option<u32> {
    match (f.system, f.user) {
        (None, None) => None,
        // `saturating_add` stops at the largest `u32` instead of wrapping round.
        (system, user) => Some(system.unwrap_or(0).saturating_add(user.unwrap_or(0))),
    }
}
