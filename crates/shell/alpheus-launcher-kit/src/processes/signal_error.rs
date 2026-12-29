//! `SignalError`, why a signal was not sent.

/// Why a signal did not go.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SignalError {
    /// The process is gone (ESRCH).
    Gone,
    /// Not allowed (EPERM).
    Denied,
    /// The pid now belongs to another process: nothing was sent.
    Reused,
    /// Anything else, including a pid that could reach a group.
    Other,
}
