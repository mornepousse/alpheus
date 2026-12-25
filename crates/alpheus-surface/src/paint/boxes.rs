//! What a flat grid and a boxed surface add to the cell loops.
//!
//! The flat backgrounds, a shape's
//! corners and glyph, and a box's own glyph rows.

use super::color::color;
use super::on_block::OnBlock;
use super::pieces::Pieces;
use super::round::{fitted_radius, round_block};
use super::shapes::{covers, shape_fill};
use crate::boxed::content::Boxed;
use crate::boxed::shape_kind::ShapeKind;
use crate::grid::cell::CONT;
use crate::grid::cells::Grid;
use crate::grid::tint::Tint;
use alpheus_common::theme::rgb::Rgb;
use alpheus_common::theme::roles::Roles;
use alpheus_paint::border::frame::CHIP_INSET;
use alpheus_paint::fonts::{Fonts, MAX_CACHE};
use alpheus_paint::glyphs::blend::blend;
use alpheus_paint::pixels::rect;
use cosmic_text::Color;

/// What the grid painting does for a boxed surface and a flat bar, behind `GridPaint`.
pub(super) trait BoxPieces {
    /// `grid`'s cells in a band `height` px tall, the first one `x0` px from the band's left edge:
    /// the cell backgrounds that differ from the surface's (`base`), then the glyphs (`glyphs`, with
    /// the pills inks `on`). The band's own background is the caller's.
    #[expect(clippy::too_many_arguments, reason = "a painter's call: the pixel buffer, its size and what is drawn")]
    fn paint_cells<T>(&mut self, grid: &Grid<T>, roles: &Roles, base: Rgb, px: &mut [u8], width: u32, height: u32, x0: u32, on: &[OnBlock]);

    /// The backgrounds of `grid`'s cells that differ from the surface's (`base`), each over the
    /// band's whole height: a bar's flat look and every boxed surface.
    #[expect(clippy::too_many_arguments, reason = "a painter's call: the pixel buffer, its size and what is drawn")]
    fn flat_backgrounds<T>(&self, grid: &Grid<T>, roles: &Roles, base: Rgb, px: &mut [u8], width: u32, height: u32, x0: u32);

    /// `ch` in `ink`, its inked pixels centred in x ∈ [x.0, x.1) × y ∈ [y.0, y.1) (a tile's glyph,
    /// whatever its width: a wide one's whole ink is centred), `TILE_GLYPH_ZOOM` times the text's
    /// size, or the text's when that would not fit inside the tile's ring with a pixel to spare.
    /// Its pixels are read twice from the glyph cache, once to measure them and once to blend
    /// them. Whether it inked anything: a character no loaded face has draws nothing.
    #[expect(clippy::too_many_arguments, reason = "a painter's call: the pixel buffer, its size and what is drawn")]
    fn centred_glyph(&mut self, ch: char, x: (u32, u32), y: (u32, u32), ink: Rgb, px: &mut [u8], width: u32, height: u32) -> bool;

    /// Fills x ∈ [x.0, x.1) × y ∈ [y.0, y.1), cut to `clip` (x and y spans), with `fill` and
    /// rounds its corners (`radius` logical px, fitted to its size) onto the colour its top left pixel had before.
    #[expect(clippy::too_many_arguments, reason = "a painter's call: the pixel buffer, its size and what is drawn")]
    fn rounded(
        &mut self,
        px: &mut [u8],
        width: u32,
        height: u32,
        x: (u32, u32),
        y: (u32, u32),
        clip: ((u32, u32), (u32, u32)),
        fill: Rgb,
        radius: u32,
        scale: i32,
    );

    /// Row `i` of `b`'s glyphs, as `glyphs` draws a box's (no pills, no underline), each on the
    /// fill of the shape under its cell, `base` off every shape. A cell's own `Tint::Bg` is that
    /// fill: `cell_backgrounds` paints no `Tint::Bg` cell, so the shape stays behind it, and a
    /// glyph in `Tint::Bg` is cut in the shape's colour. A cell with a background of its own
    /// cuts its glyph in that background, shape or not.
    #[expect(clippy::too_many_arguments, reason = "a painter's call: the pixel buffer, its size and what is drawn")]
    fn boxed_glyphs<T>(
        &mut self,
        b: &Boxed<T>,
        i: usize,
        row: &Grid<T>,
        roles: &Roles,
        base: Rgb,
        px: &mut [u8],
        width: u32,
        height: u32,
        x0: u32,
    );
}

impl BoxPieces for Fonts {
    fn paint_cells<T>(
        &mut self,
        grid: &Grid<T>,
        roles: &Roles,
        base: Rgb,
        px: &mut [u8],
        width: u32,
        height: u32,
        x0: u32,
        on: &[OnBlock],
    ) {
        self.flat_backgrounds(grid, roles, base, px, width, height, x0);
        self.glyphs(grid, roles, base, px, width, height, x0, on, false);
    }

    fn flat_backgrounds<T>(&self, grid: &Grid<T>, roles: &Roles, base: Rgb, px: &mut [u8], width: u32, height: u32, x0: u32) {
        self.fill_cells(grid, px, width, height, x0, |_, c| match c.style.bg {
            Tint::Bg => super::fill::Fill::None,
            bg => super::fill::Fill::Whole(color(roles, base, bg)),
        });
    }

    fn centred_glyph(&mut self, ch: char, x: (u32, u32), y: (u32, u32), ink: Rgb, px: &mut [u8], width: u32, height: u32) -> bool {
        if self.cache.image_cache.len() >= MAX_CACHE {
            self.cache.image_cache.clear();
            self.cache.outline_command_cache.clear();
        }
        let Rgb(r, g, b) = ink;
        let base = Color::rgb(r, g, b);
        // Room inside the ring (one px) and a px more on each side, and the chip's inset.
        let e = self.scale.max(1) as u32;
        let room = (x.1.saturating_sub(x.0).saturating_sub(4 * e), y.1.saturating_sub(y.0).saturating_sub(2 * (CHIP_INSET + 2) * e));
        let fits = |(l, t, r, b): (i32, i32, i32, i32)| i64::from(r - l) < i64::from(room.0) && i64::from(b - t) < i64::from(room.1);
        let zoomed = self.shaped_at(ch, false, true);
        let (shaped, (left, top, right, bottom)) = match self.ink_bounds(&zoomed, base) {
            None => return false,
            Some(bounds) if fits(bounds) => (zoomed, bounds),
            Some(_) => {
                let plain = self.shaped(ch, false);
                let Some(bounds) = self.ink_bounds(&plain, base) else { return false };
                (plain, bounds)
            }
        };
        // Twice the offset: the rectangle's centre less the ink's, both doubled to stay in integers.
        let span = |a: u32, b: u32| i64::from(a) + i64::from(b);
        let shift = |rect: i64, lo: i32, hi: i32| i32::try_from((rect - i64::from(lo) - i64::from(hi) - 1).div_euclid(2)).unwrap_or(0);
        let (ox, oy) = (shift(span(x.0, x.1), left, right), shift(span(y.0, y.1), top, bottom));
        for g in shaped.iter() {
            let tint = g.color_opt.unwrap_or(base);
            self.cache.with_pixels(&mut self.fs, g.cache_key, tint, |dx, dy, c| {
                blend(px, width, height, ox.saturating_add(g.dx + dx), oy.saturating_add(g.y + dy), c);
            });
        }
        true
    }

    fn rounded(
        &mut self,
        px: &mut [u8],
        width: u32,
        height: u32,
        x: (u32, u32),
        y: (u32, u32),
        clip: ((u32, u32), (u32, u32)),
        fill: Rgb,
        radius: u32,
        scale: i32,
    ) {
        let (x, y) = ((x.0.max(clip.0.0), x.1.min(clip.0.1)), (y.0.max(clip.1.0), y.1.min(clip.1.1)));
        if x.0 >= x.1 || y.0 >= y.1 {
            return;
        }
        let o = (y.0 as usize * width as usize + x.0 as usize) * 4;
        let Some(under) = px.get(o..o + 4).and_then(|p| <[u8; 4]>::try_from(p).ok()) else { return };
        rect(px, width, height, x, y, fill);
        // A shape too small for its radius takes a smaller one, as the bar's blocks do.
        let radius = fitted_radius(radius, x.1 - x.0, y.1 - y.0, scale);
        round_block(px, width, height, x, y, self.masks.get(radius, scale), under, None);
    }

    fn boxed_glyphs<T>(
        &mut self,
        b: &Boxed<T>,
        i: usize,
        row: &Grid<T>,
        roles: &Roles,
        base: Rgb,
        px: &mut [u8],
        width: u32,
        height: u32,
        x0: u32,
    ) {
        for (col, c) in row.cells().iter().enumerate() {
            if c.ch == ' ' || c.ch == CONT {
                continue;
            }
            let on = b.shapes.iter().rev().find(|sh| covers(sh, i, col));
            let under = if c.style.bg != Tint::Bg {
                color(roles, base, c.style.bg)
            } else {
                on.map_or(base, |sh| shape_fill(roles, base, sh.kind))
            };
            // A glyph on a chip stays inside it: a full-height one (the search field's cursor)
            // would otherwise reach past its inset.
            let inset = CHIP_INSET * self.scale.max(1) as u32;
            let rows = match on {
                Some(sh) if matches!(sh.kind, ShapeKind::Chip(_) | ShapeKind::Ringed(_) | ShapeKind::Key(_)) => (
                    if i == sh.row { inset } else { 0 },
                    if i + 1 == sh.row + usize::from(sh.rows) { height.saturating_sub(inset) } else { height },
                ),
                _ => (0, height),
            };
            let x = x0 + self.edge(col);
            self.glyph(c.ch, c.style.bold, x as f32, color(roles, under, c.style.fg), px, width, rows);
        }
    }
}
