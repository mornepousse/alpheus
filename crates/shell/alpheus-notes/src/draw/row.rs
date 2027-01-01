//! `Row`, what the title row shows: the tabs fitted to the room it has.
//!
//! Never: panic, or log.
//! See: docs/features/notes.md

use crate::draw::look::Look;
use crate::draw::span::Span;
use crate::tabs::list::Tabs;
use crate::tabs::name::NAME_CELLS;
use alpheus_bar::layout::grid;

/// The blanks between two tabs.
const GAP: u16 = 2;
/// The narrowest an other tab's name gets cut before only its digit is left.
const MIN_OTHER: u16 = 3;

/// What the title row shows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Row {
    /// One tab: the word `Notes`.
    Title,
    /// The tabs, with click targets.
    Tabs(Vec<Span>),
    /// `3/7 courses`: no click target.
    Narrow(String),
}

/// The row with the others' names cut to `others` cells, or only their digit; its width with it.
fn laid_out(tabs: &Tabs, current_name: &str, others: Option<u16>) -> (Vec<Span>, u16) {
    let mut spans = Vec::with_capacity(tabs.list().len() * 2);
    let mut column = 0u16;
    for (i, tab) in tabs.list().iter().enumerate() {
        let current = i == tabs.current();
        if i > 0 {
            column += GAP;
        }
        let digit_look = if current { Look::Current } else { Look::Other };
        let digit = if current || others.is_some() { format!("{} ", i + 1) } else { (i + 1).to_string() };
        column += grid::text_width(&digit);
        spans.push(Span { tab: i, column: column - grid::text_width(&digit), text: digit, look: digit_look });
        let name = match (current, others) {
            (true, _) => {
                let shown = if tab.pinned { format!("★{current_name}") } else { current_name.to_string() };
                grid::truncate::truncate(&shown, NAME_CELLS)
            }
            (false, Some(w)) => {
                let shown = if tab.pinned { format!("★{}", tab.name) } else { tab.name.clone() };
                grid::truncate::truncate(&shown, w)
            }
            (false, None) => continue,
        };
        let look = if tab.read_only { Look::Warn } else { digit_look };
        let width = grid::text_width(&name);
        spans.push(Span { tab: i, column, text: name, look });
        column += width;
    }
    (spans, column)
}

/// The title row for `room` cells; the first that fits of: every name whole (12 cells), the others'
/// names cut together (11 down to 3), the others' digits only, then `position/count name`.
pub fn fit(tabs: &Tabs, current_name: &str, room: u16) -> Row {
    if tabs.list().len() < 2 {
        return Row::Title;
    }
    let widths = (MIN_OTHER..NAME_CELLS).rev().map(Some).chain([None]);
    for others in std::iter::once(Some(NAME_CELLS)).chain(widths) {
        let (spans, end) = laid_out(tabs, current_name, others);
        if end <= room {
            return Row::Tabs(spans);
        }
    }
    let text = format!("{}/{} {current_name}", tabs.current() + 1, tabs.list().len());
    Row::Narrow(grid::truncate::truncate(&text, room))
}
