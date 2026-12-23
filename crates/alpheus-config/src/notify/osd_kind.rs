//! `OsdKind`, one kind of event the OSD shows.

use crate::bar::needs::Needs;
use serde::Deserialize;

/// What a pill can show (`[osd] kinds`). The three levels are on by default; the passive kinds are
/// opt-in. See docs/decisions.md, "An OSD kind is opt-in and brings the source it reads".
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum OsdKind {
    /// The default sink's level, and its name card on a switch.
    Volume,
    /// The default source's mute flip.
    Mic,
    /// The backlight, on `alpheus-launch --osd brightness`.
    Brightness,
    /// The adapter powered on or off.
    Bluetooth,
    /// Do-not-disturb on or off, while alpheus serves notifications.
    Dnd,
    /// The active power profile.
    Profile,
    /// The keyboard layout.
    Layout,
    /// A new track while playing.
    Track,
}

impl OsdKind {
    /// The word `bar.toml` uses.
    pub fn name(self) -> &'static str {
        match self {
            OsdKind::Volume => "volume",
            OsdKind::Mic => "mic",
            OsdKind::Brightness => "brightness",
            OsdKind::Bluetooth => "bluetooth",
            OsdKind::Dnd => "dnd",
            OsdKind::Profile => "profile",
            OsdKind::Layout => "layout",
            OsdKind::Track => "track",
        }
    }

    /// The source the kind reads, started for it when `osd` is in `modules` (`modules::needs::needs_of`).
    /// Brightness is read on request and do-not-disturb comes from the notifications module: none.
    pub fn needs(self) -> Needs {
        match self {
            OsdKind::Volume | OsdKind::Mic => Needs::SOUND.or(Needs::OSD_SCOPE),
            OsdKind::Bluetooth => Needs::BLUETOOTH,
            OsdKind::Profile => Needs::POWER_PROFILE,
            OsdKind::Track => Needs::MEDIA,
            OsdKind::Layout => Needs::KEYBOARD,
            OsdKind::Brightness | OsdKind::Dnd => Needs::NONE,
        }
    }
}
