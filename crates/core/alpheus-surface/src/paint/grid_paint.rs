//! `Fonts` painting a flat grid and a boxed surface: the lock's two drawings and the bar's `flat`.

use super::boxes::BoxPieces;
use super::color::color;
use super::plot::plot;
use super::shapes::{paint_shapes, row_y};
use crate::boxed::content::Boxed;
use crate::boxed::edge::Edge;
use crate::grid::cells::Grid;
use crate::grid::tint::Tint;
use alpheus_common::theme::roles::Roles;
use alpheus_paint::border::frame::{Frame, draw_frame};
use alpheus_paint::border::frame_ink::FrameInk;
use alpheus_paint::fonts::Fonts;
use alpheus_paint::pixels::{fill, rect};

/// The grid painting a `Fonts` does: the bar's cells and the boxed surfaces' rows. A trait here
/// (`Fonts` lives in `alpheus-paint`, which knows no grid), so call sites only gain a `use`.
pub trait GridPaint {
    /// A bar: `grid` on `roles.bar_bg` — `flat`'s reference, which `paint_bar` reproduces byte for byte.
    fn paint<T>(&mut self, grid: &Grid<T>, roles: &Roles, px: &mut [u8], width: u32, height: u32, scale: i32);

    /// The frame of a box whose outermost content is `edge`, at `scale` (`Frame::new`,
    /// `Frame::around_shapes`), measured once per scale.
    fn boxed_frame(&mut self, scale: i32, edge: Edge) -> Frame;

    /// Paints a boxed surface `width` × `height` px: the surface's background, its rounded shapes
    /// (`paint_shapes`: cards, chips, the selection's band, switches), the rows' cells
    /// `frame.side` px from the left and `frame.top` from the top, each `row_height` px tall, the
    /// separator and divider lines, and last the frame, drawn at the surface's own edge (outside
    /// its rounded corners stays transparent). Rows that do not fit are not painted. The surface is
    /// `roles.popup_bg`, the lines `roles.border_over(popup_bg)`, the frame the same or `roles.urgent`
    /// (`frame_ink`).
    #[expect(clippy::too_many_arguments, reason = "a painter's call: the pixel buffer, its size and what is drawn")]
    fn paint_boxed<T>(
        &mut self,
        b: &Boxed<T>,
        roles: &Roles,
        px: &mut [u8],
        width: u32,
        height: u32,
        row_height: u32,
        scale: i32,
        frame_ink: FrameInk,
    );
}

impl GridPaint for Fonts {
    fn paint<T>(&mut self, grid: &Grid<T>, roles: &Roles, px: &mut [u8], width: u32, height: u32, scale: i32) {
        if px.len() < (width as usize) * (height as usize) * 4 {
            return; // inconsistent buffer: do nothing rather than panic
        }
        self.set_scale(scale);
        fill(px, width, 0, width, height, roles.bar_bg);
        self.paint_cells(grid, roles, roles.bar_bg, px, width, height, 0, &[]);
    }

    fn boxed_frame(&mut self, scale: i32, edge: Edge) -> Frame {
        self.frame_around(scale, edge == Edge::Shapes)
    }

    fn paint_boxed<T>(
        &mut self,
        b: &Boxed<T>,
        roles: &Roles,
        px: &mut [u8],
        width: u32,
        height: u32,
        row_height: u32,
        scale: i32,
        frame_ink: FrameInk,
    ) {
        if px.len() < (width as usize) * (height as usize) * 4 {
            return; // inconsistent buffer: do nothing rather than panic
        }
        let frame = self.boxed_frame(scale, b.edge).fitted(b.cells(), self.advance, row_height, (width, height));
        let base = roles.popup_bg;
        fill(px, width, 0, width, height, base);
        paint_shapes(self, b, roles, px, width, height, row_height, &frame, scale);
        let band = width as usize * row_height as usize * 4;
        let overlay = b.overlay.iter().map(|(slot, row)| (*slot, row));
        for (i, row) in b.rows.iter().enumerate().chain(overlay) {
            let start = row_y(frame.top, i, row.nudge(), row_height) as usize * width as usize * 4;
            let Some(slice) = px.get_mut(start..start + band) else { continue };
            self.flat_backgrounds(row, roles, base, slice, width, row_height, frame.side);
            self.boxed_glyphs(b, i, row, roles, base, slice, width, row_height, frame.side);
        }
        // A selection band reaching the frame's top or bottom edge is as far from it as from the
        // sides: the first and last rows' coloured cells bleed into the vertical inset.
        let rows_end = row_y(frame.top, b.rows.len(), b.rows.last().map_or(0, Grid::nudge), row_height);
        let first = row_y(frame.top, 0, b.rows.first().map_or(0, Grid::nudge), row_height);
        let frame_end = frame.top + b.rows.len() as u32 * row_height + frame.bottom.saturating_sub(frame.side);
        let up = (frame.side.min(frame.top), first);
        let down = (rows_end, frame_end);
        for (grid, (y0, y1)) in [(b.rows.first(), up), (b.rows.last(), down)] {
            for (col, c) in grid.map_or(&[][..], |g| g.cells()).iter().enumerate() {
                if c.style.bg != Tint::Bg {
                    let x = (frame.side + self.edge(col), frame.side + self.edge(col + 1));
                    rect(px, width, height, x, (y0, y1), color(roles, base, c.style.bg));
                }
            }
        }
        let ink = roles.border_over(base); // fg_dim at 40 % over the surface
        let (w, h, s) = (width, height, frame.stroke);
        for &r in &b.separators {
            let nudge = b.rows.get(r).map_or(0, Grid::nudge);
            let y = row_y(frame.top, r, nudge, row_height) + row_height.saturating_sub(s) / 2;
            rect(px, w, h, (s, w.saturating_sub(s)), (y, y + s), ink);
        }
        if let Some(c) = b.divider {
            let (left, right) = (self.edge(usize::from(c)), self.edge(usize::from(c) + 1));
            let x = frame.side + left + (right - left).saturating_sub(s) / 2;
            rect(px, w, h, (x, x + s), (s, h.saturating_sub(s)), ink);
        }
        let inset = 2 * scale.max(1) as u32;
        for g in &b.graphs {
            let x = (frame.side + self.edge(usize::from(g.col)), frame.side + self.edge(usize::from(g.col) + usize::from(g.width)));
            let y = (
                (frame.top + g.row as u32 * row_height + inset),
                (frame.top + (g.row as u32 + u32::from(g.rows)) * row_height).saturating_sub(inset),
            );
            plot(px, w, h, (x.0, y.0, x.1, y.1), g, roles, base, s, scale);
        }
        let edge = match frame_ink {
            FrameInk::Border => ink,
            FrameInk::Urgent => roles.urgent,
        };
        draw_frame(px, w, h, &frame, edge);
    }
}
