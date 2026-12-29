//! `Expiry`, what a check past its deadline came to.

/// What `Children::expire` did.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Expiry {
    /// No check in flight, or not past its deadline.
    Pending,
    /// The hung child was killed (reaped, or retried later); the spare is in use (the field goes back to idle).
    SpareTookOver,
    /// The hung child was killed (reaped, or retried later); none is left (the field says unavailable).
    NoChildLeft,
}
