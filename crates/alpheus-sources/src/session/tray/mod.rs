//! What the tray says, normalised for the bar: an item's key, status, pointer events and glyph.
//!
//! It covers an item's key and status, what the pointer did on an
//! icon, and the glyph or letter the bar draws for it.
//!
//! Pure data. The session bus's host fills these (`alpheus-session-bus`), `state::bar::Bar` keeps the
//! icons, `segments` draws them and `actions` names the gesture; so the bar links no D-Bus.
//!
//! Never:
//! - name a D-Bus type: reading a message into one of these is the bus crate's (`alpheus-session-bus`'s `codec`);
//! - hold an image: an item is a glyph or a letter, its pixmaps are never requested.
//!
//! See: docs/features/tray.md, docs/ARCHITECTURE.md ("Crates").

pub mod gesture;
pub mod glyphs;
pub mod icon;
pub mod item_key;
pub mod orientation;
pub mod status;
pub mod tray_icon;
