//! `Pick`, the VPN detail's selection, kept by the profile's uuid.
//!
//! Never: write a file, run a command, read a clock (the caller passes `now`), log a profile, or panic.
//! See: docs/features/quick-settings.md

/// The detail's selection, kept by identity (the profile's uuid), not by position.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum Pick {
    #[default]
    None,
    Profile(String),
    More,
}
