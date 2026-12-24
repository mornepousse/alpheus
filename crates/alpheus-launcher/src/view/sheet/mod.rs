//! What the command panel draws, as data: a search field, a tab strip, a list beside a detail card, a
//! footer. A source builds one `Sheet` per frame; `panel` draws it and answers a click. Types only.
//!
//! See: docs/features/launcher.md ("How it is built").

use crate::view::hints::Hint;
use crate::view::sheet::card::Card;
use crate::view::sheet::field::Field;
use crate::view::sheet::look::Look;
use crate::view::sheet::sheet_row::SheetRow;
use std::borrow::Cow;

pub mod card;
pub mod card_action;
pub mod chips;
pub mod field;
pub mod item;
pub mod look;
pub mod sheet_row;
pub mod tile;
pub mod trail;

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
