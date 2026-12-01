//! What the command panel draws, as data: a search field, a tab strip, a list of labels and
//! two-line items beside a detail card, a footer. A source (the Tools menu, the launcher's modes)
//! builds one `Sheet` per frame, borrowing its text; `panel::render_sheet` draws it and
//! `panel::hit_sheet` answers a click on it. Types only: no drawing, no state.
//!
//! See: docs/superpowers/specs/2026-12-01-menus-unify-design.md ("The launcher").

use super::Hint;
use crate::grid::{Style, Tint};
use std::borrow::Cow;

/// The search field's text.
#[derive(Debug, Clone, Copy)]
pub struct Field<'a> {
    pub text: &'a str,
    /// Drawn dim after the cursor while `text` is empty.
    pub placeholder: &'a str,
    /// Keys named in capsules at the field's right end, in reading order, when it is wide enough.
    pub keys: &'a [&'a str],
}

/// A glyph on a 3 x 2 tile: the one it asks for, the one drawn when no loaded face has it, and
/// its colour.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Tile {
    pub glyph: char,
    pub fallback: char,
    pub tint: Tint,
}

/// A row's fixed choices as chips, and the picked one.
pub type Chips<'a> = (&'a [String], Option<usize>);

/// What stands at the right of an item's first line, and under its name.
#[derive(Debug, Clone, Default)]
pub struct Trail<'a> {
    /// The cells of a quick key's capsule are kept at the right, whether `letter` shows.
    pub keyed: bool,
    pub letter: Option<char>,
    /// A switch: its cells are kept, drawn once the state is known (`Some(Some(on))`).
    pub switch: Option<Option<bool>>,
    /// `›`: Enter opens a level.
    pub chevron: bool,
    /// Chips on the second line, instead of the description (and no chevron).
    pub chips: Option<Chips<'a>>,
}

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
    pub trail: Trail<'a>,
}

/// A line of the card's actions: its words, and the keys at its right (one or two).
#[derive(Debug, Clone)]
pub struct CardAction<'a> {
    pub label: Cow<'a, str>,
    pub keys: [Option<Cow<'a, str>>; 2],
}

/// The selected item's detail card.
#[derive(Debug, Clone)]
pub struct Card<'a> {
    pub tile: Option<Tile>,
    pub title: Cow<'a, str>,
    /// Dim lines under the title.
    pub lines: Vec<(Cow<'a, str>, Style)>,
    /// A text the card wraps to its width (at most three lines), after `lines`.
    pub description: Option<&'a str>,
    pub actions: Vec<CardAction<'a>>,
    /// Dim, after a blank line under the actions.
    pub tail: Option<&'static str>,
}

#[derive(Debug, Clone)]
pub struct Sheet<'a> {
    pub field: Field<'a>,
    pub tabs: Vec<Cow<'a, str>>,
    pub open_tab: Option<usize>,
    pub rows: Vec<SheetRow<'a>>,
    /// The index, among all the source's results, of the first item of `rows` (a source lists only
    /// the page it draws; a click's result is counted from there).
    pub first: usize,
    /// The item drawn selected, an index among the items.
    pub selected: Option<usize>,
    /// The item the page keeps whole in view (the model's selection, even when it is not drawn
    /// selected), and the first one the page starts at.
    pub follow: Option<usize>,
    pub top: usize,
    pub card: Option<Card<'a>>,
    /// The footer, unless `message` takes its place; `letter_hints` instead while a drawn item
    /// carries a letter.
    pub hints: &'static [Hint],
    pub letter_hints: Option<&'static [Hint]>,
    pub message: Option<&'a str>,
    /// Drawn in the list when it holds no item.
    pub empty: &'static str,
}
