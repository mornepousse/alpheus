//! `Sig`, the signal the kill list sends.

/// What a signal asks.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Sig {
    /// SIGTERM: ask to quit.
    Term,
    /// SIGKILL: no asking.
    Kill,
}
