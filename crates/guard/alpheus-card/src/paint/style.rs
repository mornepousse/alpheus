//! What the card is drawn with: the font from bar.toml's `[font]`, the row height, the colour of
//! each tone.
//!
//! Never:
//! - read anything of bar.toml but `[font]`: the prompt is not the bar's configuration.
//!
//! See: docs/features/polkit.md.

pub use alpheus_common::config::font::font_config;
use alpheus_common::theme::rgb::Rgb;
use alpheus_common::theme::roles::Roles;

use crate::card::tone::Tone;

/// Logical px of one row: the bar's default height, so the card's text is the launcher's.
pub const ROW_HEIGHT: u32 = 22;

/// The ink of a tone and whether it is bold.
pub fn tone_style(tone: Tone, roles: &Roles) -> (Rgb, bool) {
    match tone {
        Tone::Title => (roles.fg, true),
        Tone::Text => (roles.fg, false),
        Tone::Dim => (roles.fg_dim, false),
        Tone::Error => (roles.error, false),
        Tone::Selected => (roles.accent, false),
    }
}
