//! `PowerActs`, what a battery reading makes the glue do.

use alpheus_sources::power::profile::Profile;

/// What a battery reading makes the glue do.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct PowerActs {
    pub profile: Option<Profile>,
    /// The device and the level to set.
    pub brightness: Option<(String, u8)>,
    /// The battery percent for the bubble: on the edge only, and only when something was done.
    pub saving: Option<u8>,
}
