//! `Damage`, which pixels of a bar's buffer the compositor must read again after a frame.
//!
//! The buffer is written whole each frame (`BarFrame` draws only what changed and copies the
//! rest); only the damage handed to the compositor shrinks, so the pixels are the same. The
//! compositor keeps what it shows (the last frame committed) and reads the damaged part of the new
//! buffer over it: so the damage is the difference between the last grid drawn and this one,
//! whichever of the two buffers the frame went into.

use alpheus_bar::layout::grid::Grid;
use alpheus_common::theme::settings::style::BarStyle;
use alpheus_paint::pixels::cell_edge;

/// Most spans handed to the compositor; more become one, from the first to the last.
const MAX_SPANS: usize = 8;

/// Cells kept around a changed one: a glyph may reach into its neighbours.
const MARGIN: u16 = 1;

/// Spans closer than this many cells are one: a rectangle costs the compositor more than a few
/// cells of pixels.
const MERGE_GAP: u16 = 2;

/// What a frame tells the compositor changed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(in crate::wayland) enum Damage {
    /// Nothing differs from what is shown.
    Nothing,
    /// The whole buffer.
    Full,
    /// These `(x, width)` spans of the buffer's whole height, in physical px, left to right.
    Spans(Vec<(u32, u32)>),
}

/// What changed from the grid on screen (`before`) to the one just painted (`after`), `same_size`
/// being whether the buffer is the size of the previous frame's.
///
/// Only `flat` is damaged in parts: its cells paint inside their own columns and their glyphs reach
/// at most one cell further. Every other style paints across cells (blocks, caps, arrows, glows,
/// lines, the shadow), so it keeps the whole surface damaged.
pub(in crate::wayland) fn damage(
    style: BarStyle,
    before: Option<&Grid>,
    after: &Grid,
    advance: f32,
    (width, _height): (u32, u32),
    same_size: bool,
) -> Damage {
    let Some(before) = before else { return Damage::Full };
    let same_shape = before.width() == after.width()
        && before.groups() == after.groups()
        && before.split() == after.split()
        && before.centred() == after.centred()
        && before.nudge() == after.nudge();
    if style != BarStyle::Flat || !same_size || !same_shape {
        return Damage::Full;
    }
    let columns = after.width();
    let mut spans: Vec<(u16, u16)> = Vec::new();
    for (col, (a, b)) in before.cells().iter().zip(after.cells()).enumerate() {
        if a == b {
            continue;
        }
        let start = (col as u16).saturating_sub(MARGIN);
        let end = (col as u16 + 1 + MARGIN).min(columns);
        match spans.last_mut() {
            Some(last) if start <= last.1 + MERGE_GAP => last.1 = last.1.max(end),
            _ => spans.push((start, end)),
        }
    }
    if spans.is_empty() {
        return Damage::Nothing;
    }
    if spans.len() > MAX_SPANS {
        spans = vec![(spans[0].0, spans[spans.len() - 1].1)];
    }
    Damage::Spans(
        spans
            .into_iter()
            .map(|(start, end)| {
                let (x0, x1) = (cell_edge(start, advance).min(width), cell_edge(end, advance).min(width));
                (x0, x1 - x0)
            })
            .collect(),
    )
}
