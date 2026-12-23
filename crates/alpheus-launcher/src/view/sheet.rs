//! What the command panel draws, as data: a search field, a tab strip, a list beside a detail card, a
//! footer. A source builds one `Sheet` per frame; `panel` draws it and answers a click. Types only.
//!
//! See: docs/features/launcher.md ("How it is built").

use super::Hint;
use alpheus_bar::layout::grid::{Style, Tint};
use std::borrow::Cow;

/// The search field's text.
#[derive(Debug, Clone)]
pub struct Field<'a> {
    pub text: &'a str,
    /// Drawn dim after the cursor while `text` is empty.
    pub placeholder: Cow<'a, str>,
    /// Keys named in capsules at the field's right end, in reading order, when it is wide enough.
    pub keys: &'a [&'a str],
    /// Bold in the accent before the text (a level's breadcrumb, a menu's prompt), cut from the
    /// left when too long.
    pub crumb: Option<&'a str>,
    /// One bullet per character is drawn instead of the text, which is never copied.
    pub masked: bool,
}

/// A glyph on a tile (`Look::tile_columns` wide, 2 rows): the one it asks for, the one drawn when
/// no loaded face has it, and its colour.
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
    /// Dim, right-aligned: what the old list said at the right of a row.
    pub note: Option<Cow<'a, str>>,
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

impl SheetRow<'_> {
    pub fn lines(&self) -> usize {
        match self {
            SheetRow::Label { .. } => 1,
            SheetRow::Item(i) => i.lines(),
        }
    }
}

/// A line of the card's actions: its words, and the keys at its right (up to three).
#[derive(Debug, Clone)]
pub struct CardAction<'a> {
    pub label: Cow<'a, str>,
    pub keys: [Option<Cow<'a, str>>; 3],
}

/// The selected item's detail card.
#[derive(Debug, Clone)]
pub struct Card<'a> {
    pub tile: Option<Tile>,
    pub title: Cow<'a, str>,
    /// Dim lines under the title.
    pub lines: Vec<(Cow<'a, str>, Style)>,
    /// The line of `lines` that is a path: cut in its middle when too long, not at its end.
    pub path: Option<usize>,
    /// A text the card wraps to its width (at most three lines), after `lines`.
    pub description: Option<&'a str>,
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
            actions: Vec::new(),
            picked: None,
            tail: None,
        }
    }
}

/// How a sheet is laid out. `Classic` is the launcher's modes: whole rows from the field down to
/// the footer. `Panel` is the Super+X panel's: half a row, not a whole one, between the search
/// field and the tabs, and a small gap between its tools.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Look {
    Classic,
    Panel,
}

#[derive(Debug, Clone)]
pub struct Sheet<'a> {
    pub look: Look,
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
