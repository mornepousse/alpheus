//! `Span`, a piece of the tab row, and the tab a column falls on.
//!
//! Never: panic, or log.
//! See: docs/features/notes.md

use crate::draw::look::Look;
use alpheus_bar::layout::grid;

/// A piece of the tab row: a tab's `1 ` or its name, from `column` (the row's start).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Span {
    pub tab: usize,
    pub column: u16,
    pub text: String,
    pub look: Look,
}

/// The tab whose span covers `column`, if any.
pub fn tab_at(spans: &[Span], column: u16) -> Option<usize> {
    spans.iter().find(|s| column >= s.column && column < s.column.saturating_add(grid::text_width(&s.text))).map(|s| s.tab)
}
