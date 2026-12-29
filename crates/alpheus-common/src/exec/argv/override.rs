//! `Override`, a command that has a default: left to it, turned off, or replaced.

use super::{Argv, optional};
use serde::{Deserialize, Deserializer};

/// What a file says of a command that has a default.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum Override {
    /// The key is absent.
    #[default]
    Default,
    /// The key is `[]`.
    Off,
    Run(Argv),
}

impl<'de> Deserialize<'de> for Override {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        Ok(optional(deserializer)?.map_or(Self::Off, Self::Run))
    }
}
