//! `BarGeometry`, a bar's cells in logical px, and the opaque region each style claims. That region
//! (`opaque_rects`) is what lets a compositor skip what is behind an opaque bar.

use crate::layout::grid::group::Group;
use crate::paint::rect::Rect;
use alpheus_common::theme::settings::style::BarStyle;
use alpheus_common::theme::settings::style::shape::Shape;
use alpheus_common::theme::settings::style::surface::Surface;
use alpheus_paint::pixels::cell_edge;

/// A bar surface's geometry: what turns its cells into logical px.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BarGeometry {
    /// Logical width of the bar.
    pub width: u32,
    /// Logical height of the bar (bar.toml's `height`): floating's shadow is not part of it.
    pub height: u32,
    /// Physical px per cell at `scale` (`Fonts::advance`).
    pub advance: f32,
    pub scale: i32,
    /// First column of the bar's right-hand side (`Grid::split`): where the split shapes' right
    /// band starts. `u16::MAX`: no right-hand side.
    pub split: u16,
    /// `notch`: the clock's block is centred on the bar (`Grid::centred`).
    pub centred: bool,
}

impl BarGeometry {
    /// Physical x of cell `col`'s left edge: the painter's own rounding (`cell_edge`).
    pub fn edge(&self, col: u16) -> u32 {
        cell_edge(col, self.advance)
    }

    /// Cells [start, end) as logical x, shrunk to whole logical px inside them (left edge rounded
    /// up, right edge down): an opaque claim never covers a pixel the cells only partly paint.
    pub fn inside(&self, start: u16, end: u16) -> (i32, i32) {
        let e = self.scale.max(1) as u32;
        let (left, right) = (self.edge(start).div_ceil(e), self.edge(end) / e);
        (left as i32, right.max(left) as i32)
    }
}

/// The opaque parts of a bar for `style`, into `out` (cleared first, its capacity
/// kept: no allocation once it has held a bar's rects). The full-width styles paint every pixel
/// opaque: the whole bar.
pub fn opaque_rects(style: BarStyle, groups: &[Group], geometry: &BarGeometry, out: &mut Vec<Rect>) {
    out.clear();
    let parts = style.parts();
    // `ghost` is a translucent veil: the compositor blends it, so no pixel of it is opaque.
    if parts.surface == Surface::Ghost {
        return;
    }
    match parts.shape {
        Shape::Full => {
            out.push(Rect { x: 0, y: 0, width: geometry.width as i32, height: geometry.height as i32 });
        }
        Shape::Islands => island_rects(groups, geometry, out),
        Shape::TwoBands | Shape::Wings | Shape::Tab | Shape::Notch => split_rects(style, groups, geometry, out),
        Shape::Band => band_rects(style, geometry, out),
    }
}

/// Each block, inset (`island_y`) and shrunk to whole logical px (`inside`), as two rectangles
/// that leave its rounded corners out; the radius is the painter's own (`fitted_radius` over
/// the block's physical size), so the claim never covers a corner pixel.
fn island_rects(groups: &[Group], geometry: &BarGeometry, out: &mut Vec<Rect>) {
    use crate::paint::styles::blocks::{island_radius, island_y};
    use alpheus_surface::paint::round::fitted_radius;
    let e = geometry.scale.max(1) as u32;
    // The painter's physical rows, shrunk to whole logical px (a tiny bar's odd inset).
    let (y0, y1) = island_y(geometry.height.saturating_mul(e), geometry.scale);
    let (top, bottom) = (y0.div_ceil(e), y1 / e);
    let rows = bottom.saturating_sub(top);
    let radius = island_radius(geometry.height);
    for g in groups {
        let (x0, x1) = geometry.inside(g.start, g.end);
        let physical = geometry.edge(g.end).saturating_sub(geometry.edge(g.start));
        let r = fitted_radius(radius, physical, rows.saturating_mul(e), geometry.scale) as i32;
        let (w, h, y) = (x1 - x0, rows as i32, top as i32);
        if w > 2 * r && h > 0 {
            out.push(Rect { x: x0 + r, y, width: w - 2 * r, height: h });
        }
        if h > 2 * r && w > 0 {
            out.push(Rect { x: x0, y: y + r, width: w, height: h - 2 * r });
        }
    }
}

/// Each band of a split shape, without the corners its silhouette rounds (`split::bands`),
/// from the band's top (`placement::band_top`; the notch's tab from the surface's); the radius is
/// the painter's own, fitted to the band's physical size.
fn split_rects(style: BarStyle, groups: &[Group], geometry: &BarGeometry, out: &mut Vec<Rect>) {
    use crate::paint::styles::floating::FLOAT_RADIUS;
    use alpheus_surface::paint::round::fitted_radius;
    let shape = style.parts().shape;
    let e = geometry.scale.max(1) as u32;
    let top = crate::layout::placement::band_top(style) as i32;
    for b in crate::paint::styles::split::bands(shape, groups, geometry.split, geometry.centred).iter().flatten() {
        let left = b.start.map_or(0, |c| geometry.edge(c).div_ceil(e) as i32);
        let right = b.end.map_or(geometry.width as i32, |c| (geometry.edge(c) / e) as i32);
        let edge = |c: Option<u16>, open: u32| c.map_or(open, |c| geometry.edge(c));
        let physical = edge(b.end, geometry.width.saturating_mul(e)).saturating_sub(edge(b.start, 0));
        let r = fitted_radius(FLOAT_RADIUS, physical, geometry.height.saturating_mul(e), geometry.scale) as i32;
        // The notch's tab also covers the rows above the band.
        let (y, rows) = if b.lift { (0, top + geometry.height as i32) } else { (top, geometry.height as i32) };
        crate::paint::styles::split::rects((left, right), y, rows, r, b.round, out);
    }
}

/// The rounded bar without its corners, as two rectangles; the radius is the painter's own
/// (`floating::edges` fits `FLOAT_RADIUS` to the same physical size). `geometry.height` is
/// the bar alone: the shadow below it is never claimed.
/// `halo`'s band sits `band_inset` px inside the surface, off its top, left and right: the
/// claim is offset by it and as wide as the band.
fn band_rects(style: BarStyle, geometry: &BarGeometry, out: &mut Vec<Rect>) {
    use crate::paint::styles::floating::FLOAT_RADIUS;
    use alpheus_surface::paint::round::fitted_radius;
    let e = geometry.scale.max(1) as u32;
    let inset = crate::layout::placement::band_inset(style);
    let bw = geometry.width.saturating_sub(2 * inset);
    let (pw, ph) = (bw.saturating_mul(e), geometry.height.saturating_mul(e));
    let r = fitted_radius(FLOAT_RADIUS, pw, ph, geometry.scale) as i32;
    let (x0, y0, w, h) = (inset as i32, inset as i32, bw as i32, geometry.height as i32);
    if w > 2 * r && h > 0 {
        out.push(Rect { x: x0 + r, y: y0, width: w - 2 * r, height: h });
    }
    if h > 2 * r && w > 0 {
        out.push(Rect { x: x0, y: y0 + r, width: w, height: h - 2 * r });
    }
}
