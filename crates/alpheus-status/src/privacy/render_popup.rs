//! `RenderPopup`, the privacy popup's rows: one heading per shown indicator, then its apps.

use crate::privacy::indicators::Privacy;
use alpheus_bar::layout::grid::Grid;
use alpheus_bar::layout::grid::hue::Hue;
use alpheus_bar::layout::grid::style::Style;
use alpheus_bar::layout::grid::text_width;
use alpheus_bar::widgets::boxed;
use alpheus_bar::widgets::boxed::Boxed;
use alpheus_vocab::privacy::capture::CAMERA;
use alpheus_vocab::privacy::capture::MIC;
use alpheus_vocab::privacy::capture::SCREEN;

/// The popup is at most this many cells wide, a longer name being cut.
pub const POPUP_WIDTH: u16 = 32;

/// The popup's rows, drawn from the bar's `Privacy` (a trait, since the type is the vocabulary's).
pub trait RenderPopup {
    fn render(&self) -> Boxed;
}

impl RenderPopup for Privacy {
    /// The popup, drawn inside `boxed::boxed`'s ring as the power menu is. It has
    /// one heading per shown indicator in the module's order, with its glyph in its hue (the
    /// microphone dim while the default source is muted, as in the bar), then each app indented
    /// 4 cells, or `(unnamed)`. It is as wide as its longest row plus a blank cell on each side, at
    /// most `POPUP_WIDTH`. Nothing on it can be selected (see docs/decisions.md, "The privacy popup
    /// lists apps and selects nothing").
    fn render(&self) -> Boxed {
        let mic = if self.mic_muted() { Style::MUTED } else { Style::hue(Hue::Orange) };
        let mut lines: Vec<(Option<(char, Style)>, String)> = Vec::new();
        for (i, (glyph, style, word)) in
            [(MIC, mic, "Microphone"), (CAMERA, Style::hue(Hue::Green), "Camera"), (SCREEN, Style::hue(Hue::Red), "Screen")]
                .into_iter()
                .enumerate()
        {
            let shown = [&self.shown().mic, &self.shown().camera, &self.shown().screen][i];
            if !shown.active() {
                continue;
            }
            lines.push((Some((glyph, style)), format!(" {word}")));
            for name in &shown.names {
                lines.push((None, format!("    {name}")));
            }
            if shown.names.is_empty() {
                lines.push((None, "    (unnamed)".into()));
            }
        }
        let mut longest = 0;
        for line in &lines {
            longest = longest.max(row_width(line));
        }
        // The rows are built inside a ring of one blank cell, which `boxed::boxed` removes.
        let columns = longest.saturating_add(2).min(POPUP_WIDTH) + 2;
        let mut out = vec![Grid::empty(columns)];
        for (glyph, text) in &lines {
            let mut g = Grid::empty(columns);
            let mut x = 2;
            if let Some((c, style)) = glyph {
                x = g.write(x, columns - 1, &c.to_string(), *style);
            }
            g.write(x, columns - 1, text, Style::NORMAL);
            out.push(g);
        }
        out.push(Grid::empty(columns));
        boxed::boxed(&out, &[], None)
    }
}

/// The width in cells of one popup row: its text, and its glyph if it has one.
fn row_width(line: &(Option<(char, Style)>, String)) -> u16 {
    let (glyph, text) = line;
    match glyph {
        Some((c, _)) => text_width(text) + text_width(&c.to_string()),
        None => text_width(text),
    }
}
