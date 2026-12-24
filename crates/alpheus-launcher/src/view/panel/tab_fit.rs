//! Which tabs of the strip fit in a box, and from which one the strip starts.

use super::Strip;
use crate::view::box_layout::{BoxLayout, TOOLS_INSET};
use alpheus_bar::layout::grid::text_width;
use alpheus_bar::layout::grid::truncate::truncate;
use std::borrow::Cow;

/// The widest a tab's name is drawn.
const TAB_MAX: u16 = 20;

/// The strip in box `b`: a pill per tab from the left; when they do not fit, it starts as far
/// right as the open tab needs, two cells kept at each cut end for its mark (at the left only
/// once it starts past the first tab).
pub(in crate::view) fn strip<'a>(names: &[Cow<'a, str>], active: usize, b: &BoxLayout) -> Strip<'a> {
    // A borrowed name stays borrowed: only one wider than `TAB_MAX`, cut, is a new string.
    let shown = |name: &Cow<'a, str>| if text_width(name) <= TAB_MAX { name.clone() } else { Cow::Owned(truncate(name, TAB_MAX)) };
    let widths: Vec<u16> = names.iter().map(|name| text_width(&shown(name)) + 2).collect();
    let (start, end) = (1 + TOOLS_INSET, b.columns.saturating_sub(1 + TOOLS_INSET));
    let span = |from: usize, to: usize| widths[from..=to].iter().map(|w| w + 1).sum::<u16>().saturating_sub(1);
    let last = widths.len().saturating_sub(1);
    let cut = !widths.is_empty() && span(0, last) > end.saturating_sub(start);
    let to = if cut { end.saturating_sub(2) } else { end };
    let from = |first: usize| if first > 0 { start + 2 } else { start };
    let (mut first, active) = (0, active.min(last));
    while cut && first < active && span(first, active) > to.saturating_sub(from(first)) {
        first += 1;
    }
    let mut x = from(first);
    let mut tabs = Vec::new();
    for (i, (name, w)) in names.iter().zip(widths).enumerate().skip(first) {
        if x + w > to {
            break;
        }
        tabs.push((i, x, w, shown(name)));
        x += w + 1;
    }
    let drawn = tabs.last().map_or(first, |(i, ..)| i + 1);
    Strip { tabs, cut_left: first > 0, cut_right: drawn < names.len() }
}
