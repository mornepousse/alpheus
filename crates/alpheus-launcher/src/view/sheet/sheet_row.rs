//! `SheetRow`, one row of the list pane.

use crate::view::sheet::item::Item;
use alpheus_bar::layout::grid::tint::Tint;
use std::borrow::Cow;

/// A row of the list: a section label (one line) or an item (two).
#[derive(Debug, Clone)]
pub enum SheetRow<'a> {
    /// Dim capitals, after a dot of `dot`'s colour when there is one.
    Label {
        dot: Option<Tint>,
        text: Cow<'a, str>,
    },
    Item(Item<'a>),
}

impl SheetRow<'_> {
    pub fn lines(&self) -> usize {
        match self {
            SheetRow::Label { .. } => 1,
            SheetRow::Item(i) => i.lines(),
        }
    }
}
