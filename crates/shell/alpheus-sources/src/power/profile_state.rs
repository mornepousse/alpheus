//! `ProfileState`, what power-profiles-daemon says: the active profile and those offered.

use crate::power::profile::Profile;

/// What power-profiles-daemon says. The default (no active profile, none offered): no daemon on
/// the system bus, the row hidden.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ProfileState {
    pub active: Option<Profile>,
    /// In the daemon's order, each once.
    pub offered: Vec<Profile>,
}
