//! `Damage`, which pixels of a bar's buffer the compositor must read again after a frame.
//!
//! The buffer is written whole each frame (`BarFrame` draws only what changed and copies the
//! rest); only the damage handed to the compositor shrinks, so the pixels are the same. The
//! compositor keeps what it shows (the last frame committed) and reads the damaged part of the new
//! buffer over it: so the damage is the difference between the last grid drawn and this one,
//! whichever of the two buffers the frame went into.
//! `damage` decides between all and parts from the grids; the parts sent are the ones the frame
//! repainted (`Damage::covering`).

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
/// Only `flat` and `calm` are damaged in parts: their cells paint inside their own columns (the
/// workspace's underline too) and their glyphs reach at most one cell further. Every other style
/// paints across cells (blocks, caps, arrows, glows, lines, the shadow), so it keeps the whole
/// surface damaged.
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
        && before.gauges() == after.gauges()
        && before.split() == after.split()
        && before.centred() == after.centred()
        && before.nudge() == after.nudge();
    if !matches!(style, BarStyle::Flat | BarStyle::Calm) || !same_size || !same_shape {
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

impl Damage {
    /// The damage of a frame `BarFrame` painted: `Full` stays; else the spans it repainted, which
    /// hold every pixel that differs, however far a glyph reaches; all of it after a whole repaint.
    pub(in crate::wayland) fn covering(self, repainted: Option<&[(u32, u32)]>) -> Damage {
        match (self, repainted) {
            (Damage::Full, _) | (_, None) => Damage::Full,
            (_, Some([])) => Damage::Nothing,
            (_, Some(spans)) => Damage::Spans(spans.to_vec()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use alpheus_bar::paint::background::Background;
    use alpheus_bar::paint::bar_frame::BarFrame;
    use alpheus_common::theme::roles::Roles;
    use alpheus_common::theme::settings::module_colors::ModuleColors;
    use alpheus_config::bar::bar_config::{DEFAULT_HEIGHT, FontConfig};
    use alpheus_paint::fonts::Fonts;
    use alpheus_surface::grid::style::Style;

    /// U+021F, U+1E27 and U+1E38 ink two cells past their own in the test fonts: when one comes or
    /// goes, or its neighbour changes, every pixel that differs between the two frames is damaged.
    #[test]
    fn the_damage_holds_every_pixel_a_far_reaching_glyph_changes() {
        let (mut fonts, _) = Fonts::load(&FontConfig::default(), DEFAULT_HEIGHT).expect("fonts (nix develop)");
        let advance = fonts.advance(1);
        let size = (cell_edge(30, advance), DEFAULT_HEIGHT);
        for style in [BarStyle::Flat, BarStyle::Calm] {
            let bg = Background { style, opacity: 1.0, module_colors: ModuleColors::Icons, groups: &[], hovered: None };
            for far in ['\u{21f}', '\u{1e27}', '\u{1e38}'] {
                let with = |ch: char| {
                    let mut g = Grid::empty(30);
                    g.write(10, 11, &ch.to_string(), Style::NORMAL);
                    g
                };
                // The active workspace's block or underline, growing by a cell and leaving.
                let active = |text: &str| {
                    let mut g = Grid::empty(30);
                    g.write(20, 24, text, Style::ACTIVE);
                    g
                };
                let (mut frame, mut before) = (BarFrame::default(), None);
                let mut shown = vec![0; (size.0 * size.1 * 4) as usize];
                let grids = [with(' '), with(far), with(' '), with(far), with('a'), active(" 1"), active(" 1 "), active(" 2"), with(' ')];
                for grid in grids {
                    let mut px = vec![0; shown.len()];
                    frame.paint(&mut fonts, &grid, &Roles::default(), &bg, &mut px, (size.0, size.1, 1));
                    let damage = damage(style, before.as_ref(), &grid, advance, size, true).covering(frame.repainted());
                    for (at, (a, b)) in shown.as_chunks::<4>().0.iter().zip(px.as_chunks::<4>().0).enumerate() {
                        let x = at as u32 % size.0;
                        let held = match &damage {
                            Damage::Full => true,
                            Damage::Nothing => false,
                            Damage::Spans(spans) => spans.iter().any(|&(x0, width)| (x0..x0 + width).contains(&x)),
                        };
                        assert!(a == b || held, "{style:?} {far:?} {}: column {x} changed outside {damage:?}", grid.text());
                    }
                    (shown, before) = (px, Some(grid));
                }
            }
        }
    }
}
