//! `Category`, a group of tools and its look.

use alpheus_bar::layout::grid::hue::Hue;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Category {
    pub name: String,
    pub icon: char,
    pub order: u16,
    /// Its hue: its tools' glyphs and its section label's dot; `None` draws them in the accent.
    pub hue: Option<Hue>,
}
