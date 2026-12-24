//! `Item`, a result's row.

use crate::view::sheet::tile::Tile;
use crate::view::sheet::trail::Trail;
use alpheus_bar::layout::grid::style::Style;
use std::borrow::Cow;

#[derive(Debug, Clone)]
pub struct Item<'a> {
    pub tile: Option<Tile>,
    pub name: Cow<'a, str>,
    /// How the name is drawn when no character is marked (`Style::NORMAL`, or urgent while it
    /// asks a question).
    pub name_style: Style,
    /// The positions of the characters a search matched, in the accent.
    pub marks: &'a [u32],
    /// Dim, under the name.
    pub description: Option<Cow<'a, str>>,
    /// The description is a path: when it is too long its middle goes, not its end.
    pub path: bool,
    /// Two lines even with nothing under the name (a tool whose description and category are
    /// both empty keeps the menu's rhythm).
    pub tall: bool,
    pub trail: Trail<'a>,
}

impl Item<'_> {
    /// The lines the item takes: two with a description, chips or `tall`, one without.
    pub fn lines(&self) -> usize {
        if self.tall || self.description.is_some() || self.trail.chips.is_some() { 2 } else { 1 }
    }
}
