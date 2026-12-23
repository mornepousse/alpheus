//! What the tray says, normalised for the bar: an item's key and status, what the pointer did on an
//! icon, and the glyph or letter the bar draws for it.
//!
//! Pure data. The session bus's host fills these (`alpheus-session-bus`), `state::bar::Bar` keeps the
//! icons, `segments` draws them and `actions` names the gesture; so the bar links no D-Bus.
//!
//! Never:
//! - name a D-Bus type: reading a message into one of these is the bus crate's (`session_bus/codec`);
//! - hold an image: an item is a glyph or a letter, its pixmaps are never requested.
//!
//! See: docs/features/tray.md, docs/ARCHITECTURE.md ("Crates").

// Codepoints verified in Nerd Fonts 3.4.
pub const STEAM: char = '\u{f04d3}'; // md-steam
pub const DISCORD: char = '\u{f066f}'; // md-discord
pub const TELEGRAM: char = '\u{f2c6}'; // fa-telegram
pub const SPOTIFY: char = '\u{f04c7}'; // md-spotify
pub const NETWORK: char = '\u{f05a9}'; // md-wifi
pub const BLUETOOTH: char = '\u{f00af}'; // md-bluetooth
pub const KDE_CONNECT: char = '\u{f0317}'; // md-lan

/// An item: its owner's unique name (":1.N", never a well-known name) and its object path.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct ItemKey {
    pub owner: String,
    pub path: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Status {
    #[default]
    Active,
    Passive,
    NeedsAttention,
}

impl Status {
    /// "Passive" | "NeedsAttention" | anything else → Active.
    pub fn parse(s: &str) -> Status {
        match s {
            "Passive" => Status::Passive,
            "NeedsAttention" => Status::NeedsAttention,
            _ => Status::Active,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Orientation {
    Vertical,
    Horizontal,
}

impl Orientation {
    /// "vertical" | "horizontal" (SNI `Scroll`).
    pub fn name(self) -> &'static str {
        match self {
            Orientation::Vertical => "vertical",
            Orientation::Horizontal => "horizontal",
        }
    }
}

/// What the pointer did on a tray icon.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Gesture {
    Left,
    Right,
    Middle,
    Scroll { delta: i32, orientation: Orientation },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Icon {
    /// A table glyph, or an override (1 or 2 cells).
    Glyph(String),
    /// Unknown application: drawn bold in the accent colour, no background.
    Letter(char),
}

/// What the bar draws for one item.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrayIcon {
    pub key: ItemKey,
    pub icon: Icon,
    pub status: Status,
}
