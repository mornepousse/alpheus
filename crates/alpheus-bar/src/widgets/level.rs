//! The level row of the OSD's pill and the quick panel's sliders: glyph, bar, percentage.

use crate::layout::grid::Grid;
use crate::layout::grid::style::Style;
use crate::layout::grid::tint::Tint;
use crate::layout::segments::glyphs::{VOLUME_HIGH, VOLUME_LOW, VOLUME_MEDIUM, VOLUME_OFF};
use alpheus_common::backends::sound::volume::Volume;

/// Cells the percentage takes: "100%", " 64%", "255%".
pub const PERCENT_CELLS: u16 = 4;

/// The volume's glyph, as the bar's sound module picks it: muted, then low below 34 %, medium
/// below 67 %, high from there.
pub fn volume_glyph(v: Volume) -> char {
    if v.muted {
        VOLUME_OFF
    } else if v.percent < 34 {
        VOLUME_LOW
    } else if v.percent < 67 {
        VOLUME_MEDIUM
    } else {
        VOLUME_HIGH
    }
}

/// The glyph's style: accent, or dim when muted.
pub fn glyph_style(v: Volume) -> Style {
    if v.muted { Style::MUTED } else { Style::ACCENT }
}

/// The percentage, right-aligned in the last `PERCENT_CELLS` before `end`; on the selection band
/// when `selected` (the quick panel's slider rows).
pub fn percent(g: &mut Grid, end: u16, v: Volume, selected: bool) {
    let style = match (selected, v.muted) {
        (true, _) => Style::SELECTED,
        (false, true) => Style::MUTED,
        (false, false) => Style::NORMAL,
    };
    g.write(end.saturating_sub(PERCENT_CELLS), end, &format!("{:>3}%", v.percent), style);
}

/// "G ━━━━━━━━━━━━━━━━─────────  64%" from `at` to `end` (excluded): the glyph, a space, the bar,
/// one blank cell, the percentage. Filled in the accent, the rest dim; muted, all dim; above
/// 100 %, the whole bar in `warn`. `selected` (the quick panel's slider rows): the whole of it on the
/// selection band, the bar cells keeping their own foreground (accent, dim, warn).
pub fn level(g: &mut Grid, at: u16, end: u16, glyph: char, v: Volume, selected: bool) {
    let pick = |s: Style| if selected { Style::SELECTED } else { s };
    let bar = end.saturating_sub(at).saturating_sub(3 + PERCENT_CELLS);
    let x = g.write(at, end, &glyph.to_string(), pick(glyph_style(v)));
    let x = g.write(x, end, " ", pick(Style::NORMAL));
    let over = v.percent > 100;
    // Above 100 % the whole bar is filled and the real number is still shown.
    // Otherwise percent ≤ 100, so filled ≤ bar.
    let filled = if over { bar } else { (u32::from(v.percent) * u32::from(bar) / 100) as u16 };
    let (on, off) = match (v.muted, over) {
        (true, _) => (Style::MUTED, Style::MUTED),
        (false, true) => (Style::WARN, Style::WARN),
        (false, false) => (Style::ACCENT, Style::MUTED),
    };
    // On the selection band each cell keeps its own colour for the text and takes the band's
    // background.
    let band = |s: Style| if selected { Style { bg: Tint::Selection, ..s } } else { s };
    let (on, off) = (band(on), band(off));
    let x = g.write(x, end, &"━".repeat(usize::from(filled)), on);
    g.write(x, end, &"─".repeat(usize::from(bar.saturating_sub(filled))), off);
    percent(g, end, v, selected);
}
