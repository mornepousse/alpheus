//! `Outcome`, where a VPN attempt stands after a state or the clock.
//!
//! Never: write a file, run a command, read a clock (the caller passes `now`), log a profile, or panic.
//! See: docs/features/quick-settings.md

/// Where an attempt stands after a state or the clock.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Outcome {
    Waiting,
    /// Activated: done.
    Connected,
    /// NetworkManager or the profile went: why, for the log; no `failed` mark.
    Gone(&'static str),
    /// Why, for the log; the profile shows `failed`.
    Failed(&'static str),
}
