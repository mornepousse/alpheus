//! `TimerChip`, the timer's block in the bar, and its glyphs.

use super::chip_look::ChipLook;

// The chip's glyphs: Material Design icons of the Nerd Font (the bar's icon font). The comment on
// each line is the icon's name.
pub const TIMER: char = '\u{f051b}'; // md-timer_outline
pub const DONE: char = '\u{f009e}'; // md-bell_ring

/// The chip is the timer's small block in the bar. It shows a glyph and, except at rest, a text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TimerChip {
    pub glyph: char,
    pub text: Option<String>,
    pub look: ChipLook,
}
