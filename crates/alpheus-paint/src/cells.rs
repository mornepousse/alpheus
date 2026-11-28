//! A terminal cell painted as pixels: what a surface drawn by ratatui, not by the bar's grid,
//! needs from the font. The caller resolves colours and modifiers (reversed, dim) to a `CellStyle`.

use crate::fonts::Fonts;
use crate::pixels::{cell_edge, rect};
use alpheus_common::theme::Rgb;

/// A cell's colours and the two modifiers the painter draws.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CellStyle {
    pub fg: Rgb,
    pub bg: Rgb,
    pub bold: bool,
    pub underline: bool,
}

/// Where cell (0, 0) is and how big a cell is, in physical px.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CellGeometry {
    /// Top-left of cell (0, 0).
    pub origin: (u32, u32),
    pub advance: f32,
    pub row_height: u32,
}

impl Fonts {
    /// Fills the cell's rectangle (`span` cells wide: 1, or 2 for a wide symbol) with `bg`, draws
    /// `ch` in `fg`, then an underline: `max(1, scale)` px thick, one scaled px under the baseline.
    /// `size` is the buffer's width and height in px; whatever falls outside it is left alone.
    #[allow(clippy::too_many_arguments)]
    pub fn paint_cell(
        &mut self,
        px: &mut [u8],
        size: (u32, u32),
        g: &CellGeometry,
        col: u16,
        row: u16,
        span: u8,
        ch: char,
        style: CellStyle,
    ) {
        let (width, height) = size;
        let x0 = g.origin.0.saturating_add(cell_edge(col, g.advance));
        let x1 = g.origin.0.saturating_add(cell_edge(col.saturating_add(u16::from(span.max(1))), g.advance));
        let y0 = g.origin.1.saturating_add(u32::from(row).saturating_mul(g.row_height));
        let y1 = y0.saturating_add(g.row_height);
        if x0 >= width || y0 >= height || px.len() < width as usize * height as usize * 4 {
            return;
        }
        rect(px, width, height, (x0, x1), (y0, y1), style.bg);
        // The glyph is shaped for one row: it draws into the strip of buffer that starts at the
        // cell's row, kept to that row and to the buffer's bottom.
        let rows = g.row_height.min(height - y0);
        let strip = &mut px[y0 as usize * width as usize * 4..];
        if ch != ' ' {
            self.glyph(ch, style.bold, x0 as f32, style.fg, strip, width, (0, rows));
        }
        if style.underline {
            let thickness = self.scale.max(1) as u32;
            let top = g.row_height.saturating_sub(self.measure_ink().bottom).min(g.row_height.saturating_sub(thickness));
            rect(strip, width, rows, (x0, x1), (top, top + thickness), style.fg);
        }
    }
}

#[cfg(test)]
mod tests;
