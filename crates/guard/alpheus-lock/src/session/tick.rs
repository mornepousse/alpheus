//! `Tick`, what reading the minute timer said.

/// What reading the timer said.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tick {
    /// The minute boundary passed.
    Minute,
    /// The wall clock was stepped (resume, NTP, `date -s`): the time shown may be wrong.
    Stepped,
    /// Nothing to read (a spurious wake-up).
    Nothing,
}
