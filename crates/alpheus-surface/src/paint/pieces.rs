//! The loops over a grid's cells: the backgrounds a policy picks, and the glyphs.
//!
//! The one loop under every look: the bar's blocks, the flat bar, a box's rows. What a cell's
//! background is, is the caller's closure; this file only walks the cells and places them.

use super::{OnBlock, color, in_state};
use crate::grid::{CONT, Cell, Grid, Style, Tint};
use alpheus_common::theme::{Rgb, Roles};
use alpheus_paint::fonts::Fonts;
use alpheus_paint::pixels::rect;

/// What `fill_cells` paints for one cell's background.
#[derive(Debug, Clone, Copy)]
pub enum Fill {
    /// Nothing: the surface shows.
    None,
    /// `ink` over the cell's columns and the band's whole height.
    Whole(Rgb),
    /// `ink` over the cell's columns cut to the physical x span `x` and the rows `y` (a block's).
    Within { ink: Rgb, x: (u32, u32), y: (u32, u32) },
}

/// A cell's style under `underline` (2026-10-08): the active workspace has no fill, its text
/// is `accent`; the 2 px accent underline marks it. Every other style is the cell's own.
pub fn underlined(s: Style) -> Style {
    if s == Style::ACTIVE { Style { fg: Tint::Accent, bg: Tint::Bg, bold: s.bold } } else { s }
}

/// What the grid painting does in cell loops, behind `GridPaint` and the bar's painting.
pub trait Pieces {
    /// Fills the backgrounds `fill` picks, cell by cell: `Fill::Whole` over the band's whole
    /// height, `Fill::Within` cut to its own x span and rows. The one loop under every policy.
    #[allow(clippy::too_many_arguments)]
    fn fill_cells<T>(&self, grid: &Grid<T>, px: &mut [u8], width: u32, height: u32, x0: u32, fill: impl FnMut(usize, &Cell) -> Fill);

    /// `grid`'s glyphs. A glyph inside one of the `on` blocks (pills) takes the block's ink (its
    /// muted ink for a muted cell) unless its cell is in a state (`in_state`). Under
    /// `underline`, the active workspace's text is `accent` (`underlined`).
    #[allow(clippy::too_many_arguments)]
    fn glyphs<T>(
        &mut self,
        grid: &Grid<T>,
        roles: &Roles,
        base: Rgb,
        px: &mut [u8],
        width: u32,
        height: u32,
        x0: u32,
        on: &[OnBlock],
        underline: bool,
    );
}

impl Pieces for Fonts {
    fn fill_cells<T>(&self, grid: &Grid<T>, px: &mut [u8], width: u32, height: u32, x0: u32, mut fill: impl FnMut(usize, &Cell) -> Fill) {
        let advance = self.advance;
        let edge = |col: usize| x0 + ((col as f32) * advance).round() as u32;
        for (col, c) in grid.cells().iter().enumerate() {
            let (ink, x, y) = match fill(col, c) {
                Fill::None => continue,
                Fill::Whole(ink) => (ink, (edge(col), edge(col + 1)), (0, height)),
                Fill::Within { ink, x, y } => (ink, (edge(col).max(x0 + x.0), edge(col + 1).min(x0 + x.1)), y),
            };
            rect(px, width, height, x, y, ink);
        }
    }

    fn glyphs<T>(
        &mut self,
        grid: &Grid<T>,
        roles: &Roles,
        base: Rgb,
        px: &mut [u8],
        width: u32,
        height: u32,
        x0: u32,
        on: &[OnBlock],
        underline: bool,
    ) {
        let advance = self.advance;
        let edge = |col: usize| x0 + ((col as f32) * advance).round() as u32;
        for (col, c) in grid.cells().iter().enumerate() {
            if c.ch == ' ' || c.ch == CONT {
                continue;
            }
            let style = if underline { underlined(c.style) } else { c.style };
            let own = color(roles, base, style.fg);
            let over = on.iter().find(|b| usize::from(b.start) <= col && col < usize::from(b.end));
            if over.is_some_and(|b| b.hidden) {
                continue;
            }
            let ink = if in_state(style) { own } else { over.map_or(own, |b| if c.style.fg == Tint::FgDim { b.muted } else { b.ink }) };
            self.glyph(c.ch, c.style.bold, edge(col) as f32, ink, px, width, (0, height));
        }
    }
}
