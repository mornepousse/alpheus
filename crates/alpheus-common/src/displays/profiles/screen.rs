//! `ProfileScreen`, one screen of a profile.

use crate::displays::geometry::placement::Placement;
use crate::displays::mode::Mode;
use crate::displays::scale::Scale;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProfileScreen {
    /// Identity (or an older compositor description): see `Output::is`.
    pub description: String,
    /// Connector hint, only to tell identical screens apart.
    pub connector: Option<String>,
    pub enabled: bool,
    /// Required for an active screen.
    pub mode: Option<Mode>,
    pub scale: Scale,
    /// Rotation 0-7 (`wl_output_transform`).
    pub transform: u8,
    pub placement: Placement,
}
