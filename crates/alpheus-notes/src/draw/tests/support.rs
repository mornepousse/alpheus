//! What the tab row's tests share: a list of named tabs, a span, a row's spans.

use crate::draw::look::Look;
use crate::draw::row::Row;
use crate::draw::span::Span;
use crate::tabs::list::Tabs;

pub(super) const L12: &str = "abcdefghijkl";

/// Tabs named `names` (files 1.. in order), the one at `current` showing.
pub(super) fn named(names: &[&str], current: usize) -> Tabs {
    let numbers: Vec<u8> = (1..=names.len() as u8).collect();
    let mut t = Tabs::listed(&numbers, Some(current as u8 + 1));
    for (i, name) in names.iter().enumerate() {
        t.refresh(i, name.to_string(), false);
    }
    t
}

pub(super) fn span(tab: usize, column: u16, text: &str, look: Look) -> Span {
    Span { tab, column, text: text.to_string(), look }
}

pub(super) fn spans(row: Row) -> Vec<Span> {
    match row {
        Row::Tabs(s) => s,
        other => panic!("not a tab row: {other:?}"),
    }
}
