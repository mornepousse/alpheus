//! The timer chip of the bar: its glyphs and how it is drawn.
//!
//! See: docs/features/timer.md

// The chip's glyphs: Material Design icons of the Nerd Font (the bar's icon font). The comment on
// each line is the icon's name.
pub const TIMER: char = '\u{f051b}'; // md-timer_outline
pub const DONE: char = '\u{f009e}'; // md-bell_ring

/// How the chip is drawn, which the bar turns into colours.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChipLook {
    Idle,
    Running,
    Paused,
    Done,
    /// A scheduled shutdown is in its last minute.
    Warn,
}

/// The chip is the timer's small block in the bar. It shows a glyph and, except at rest, a text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TimerChip {
    pub glyph: char,
    pub text: Option<String>,
    pub look: ChipLook,
}
