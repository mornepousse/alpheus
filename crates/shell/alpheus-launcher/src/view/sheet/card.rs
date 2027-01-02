//! `Card`, the detail card at the right of the list.

use crate::view::sheet::card_action::CardAction;
use crate::view::sheet::tile::Tile;
use alpheus_bar::layout::grid::style::Style;
use std::borrow::Cow;

/// The selected item's detail card.
#[derive(Debug, Clone)]
pub struct Card<'a> {
    pub tile: Option<Tile>,
    pub title: Cow<'a, str>,
    /// Dim lines under the title.
    pub lines: Vec<(Cow<'a, str>, Style)>,
    /// The line of `lines` that is a path: cut in its middle when too long, not at its end.
    pub path: Option<usize>,
    /// A text the card wraps to its width (at most three lines unless `whole`), after `lines`.
    pub description: Option<&'a str>,
    /// `description` takes every line left above the actions (a clipboard entry's preview).
    pub whole: bool,
    pub actions: Vec<CardAction<'a>>,
    /// The action ← and → picked, banded.
    pub picked: Option<usize>,
    /// Dim, after a blank line under the actions.
    pub tail: Option<&'static str>,
}

impl Card<'_> {
    /// A card with nothing on it yet.
    pub fn bare() -> Self {
        Card {
            tile: None,
            title: Cow::Borrowed(""),
            lines: Vec::new(),
            path: None,
            description: None,
            whole: false,
            actions: Vec::new(),
            picked: None,
            tail: None,
        }
    }
}
