//! The bar's shapes: everything of a style that is not text.
//!
//! The per-style background and line passes that `Fonts::paint_bar` runs around the text pass, the
//! anti-aliased corner masks (cached per radius and scale, a few hundred bytes each), and the
//! opaque region each style claims, which is what lets a compositor skip what is behind an opaque
//! bar. Pixels are premultiplied ARGB8888, as `wl_shm` takes them (bytes B, G, R, A).
//!
//! Never:
//! - ask for blur or any other compositor effect: a layer rule of the user's does that
//!   (docs/features/themes.md);
//! - keep a mask that is not used: they are cached per radius and scale, and the memory suite's
//!   `startup_pss_per_style` and `style_switches_no_growth` measure what they cost;
//! - paint with anything but the theme's roles
//!   (`the_daemon_paints_with_roles_never_the_legacy_palette`).
//!
//! See: docs/features/themes.md ("Bar styles"), docs/measurements.md (the per-style figures and
//! the 48 switches).

use crate::grid::{Group, Style};
use alpheus_common::theme::Roles;
use alpheus_common::theme::settings::{BarStyle, ModuleColors, Shape, Surface};
pub use alpheus_paint::pixels::cell_edge;
use alpheus_paint::pixels::{fill_rect, premultiplied};

/// What the bar's background pass needs besides the grid and the roles.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Background<'a> {
    pub style: BarStyle,
    /// `ghost`'s veil alpha scale, 0.3..=1.0 (theme.toml's `opacity`).
    pub opacity: f32,
    pub module_colors: ModuleColors,
    /// The grid's blocks (`Grid::groups`).
    pub groups: &'a [Group],
    /// `dividers`: the first cell of the block under the pointer, which gets `pill_bg`; None
    /// under any other style and when the pointer is off the blocks.
    pub hovered: Option<u16>,
}

/// A rectangle in logical px, surface-local: what `wl_region.add` takes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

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
        // Each block, inset (`island_y`) and shrunk to whole logical px (`inside`), as two rectangles
        // that leave its rounded corners out; the radius is the painter's own (`fitted_radius` over
        // the block's physical size), so the claim never covers a corner pixel.
        Shape::Islands => {
            use crate::painter::blocks::{fitted_radius, island_radius, island_y};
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
        // Each band of a split shape, without the corners its silhouette rounds (`split::bands`),
        // from the band's top (`placement::band_top`; the notch's tab from the surface's); the radius is the painter's own, fitted to the band's physical size.
        Shape::TwoBands | Shape::Wings | Shape::Tab | Shape::Notch => {
            use crate::painter::blocks::fitted_radius;
            use crate::painter::floating::FLOAT_RADIUS;
            let e = geometry.scale.max(1) as u32;
            let top = crate::placement::band_top(style) as i32;
            for b in crate::painter::split::bands(parts.shape, groups, geometry.split, geometry.centred).iter().flatten() {
                let left = b.start.map_or(0, |c| geometry.edge(c).div_ceil(e) as i32);
                let right = b.end.map_or(geometry.width as i32, |c| (geometry.edge(c) / e) as i32);
                let edge = |c: Option<u16>, open: u32| c.map_or(open, |c| geometry.edge(c));
                let physical = edge(b.end, geometry.width.saturating_mul(e)).saturating_sub(edge(b.start, 0));
                let r = fitted_radius(FLOAT_RADIUS, physical, geometry.height.saturating_mul(e), geometry.scale) as i32;
                // The notch's tab also covers the rows above the band.
                let (y, rows) = if b.lift { (0, top + geometry.height as i32) } else { (top, geometry.height as i32) };
                crate::painter::split::rects((left, right), y, rows, r, b.round, out);
            }
        }
        // The rounded bar without its corners, as two rectangles; the radius is the painter's own
        // (`floating::edges` fits `FLOAT_RADIUS` to the same physical size). `geometry.height` is
        // the bar alone: the shadow below it is never claimed.
        // `halo`'s band sits `band_inset` px inside the surface, off its top, left and right: the
        // claim is offset by it and as wide as the band.
        Shape::Band => {
            use crate::painter::blocks::fitted_radius;
            use crate::painter::floating::FLOAT_RADIUS;
            let e = geometry.scale.max(1) as u32;
            let inset = crate::placement::band_inset(style);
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
    }
}

/// `underline`'s background: the bar on `bar_bg`, nothing under the blocks (the lines mark them).
pub fn underline_blocks(px: &mut [u8], width: u32, height: u32, roles: &Roles) {
    fill_rect(px, width, height, (0, width), (0, height), premultiplied(roles.bar_bg, 255));
}

/// Alpha of `underline`'s glow at its brightest, over the line.
const GLOW_ALPHA: f32 = 0.22;

/// How much of the band's height the glow climbs, from the bottom (the mockup's `70%`).
const GLOW_REACH: f32 = 0.7;

/// `underline`'s lines, over the cell backgrounds and under the text pass, per group in its hue
/// (`accent` without one, whatever the module colours say):
/// - a glow above the line: the hue over what is there, alpha `GLOW_ALPHA` at the line fading
///   linearly to nothing at `GLOW_REACH` of the band's height;
/// - two logical px of line, just above the bar's bottom border; `accent` instead under the
///   active workspace (the `Style::ACTIVE` cells);
/// - the one logical px bottom line in the border colour across the bar.
#[allow(clippy::too_many_arguments)]
pub fn underline_lines(
    px: &mut [u8],
    width: u32,
    height: u32,
    roles: &Roles,
    bg: &Background,
    active: impl Iterator<Item = (u16, u16)>,
    edge: impl Fn(u16) -> u32,
    scale: i32,
) {
    let s = scale.max(1) as u32;
    let line = (height.saturating_sub(s), height);
    let under = (height.saturating_sub(s.saturating_mul(3)), height.saturating_sub(s));
    fill_rect(px, width, height, (0, width), line, premultiplied(roles.border_over(roles.bar_bg), 255));
    let reach = height as f32 * GLOW_REACH;
    for g in bg.groups {
        let hue = match g.hue {
            Some(h) => crate::painter::color(roles, roles.bar_bg, crate::grid::Tint::Hue(h)),
            None => roles.accent,
        };
        let x = (edge(g.start).min(width), edge(g.end).min(width));
        let src = premultiplied(hue, 255);
        for y in (height as f32 - reach).ceil() as u32..under.0 {
            let d = height as f32 - y as f32 - 0.5;
            let k = (GLOW_ALPHA * (1.0 - d / reach).max(0.0) * 255.0).round() as u8;
            if k == 0 {
                continue;
            }
            for xx in x.0..x.1 {
                let o = (y as usize * width as usize + xx as usize) * 4;
                if let Some(d) = px.get_mut(o..o + 4) {
                    let p = crate::painter::blocks::over(src, [d[0], d[1], d[2], d[3]], k);
                    d.copy_from_slice(&p);
                }
            }
        }
        fill_rect(px, width, height, x, under, src);
    }
    let accent = premultiplied(roles.accent, 255);
    for (start, end) in active {
        fill_rect(px, width, height, (edge(start), edge(end)), under, accent);
    }
}

/// The runs of `Style::ACTIVE` cells in `cells`, as [start, end) columns: the active workspace.
pub fn active_runs(cells: &[crate::grid::Cell]) -> impl Iterator<Item = (u16, u16)> + '_ {
    let mut col = 0usize;
    std::iter::from_fn(move || {
        while col < cells.len() && cells[col].style != Style::ACTIVE {
            col += 1;
        }
        if col >= cells.len() {
            return None;
        }
        let start = col;
        while col < cells.len() && cells[col].style == Style::ACTIVE {
            col += 1;
        }
        Some((start as u16, col as u16))
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::grid::{Cell, Group, GroupKind};

    const GEOMETRY: BarGeometry = BarGeometry { width: 1280, height: 22, advance: 8.4, scale: 1, split: u16::MAX, centred: false };

    // ---- the opaque region ----

    #[test]
    fn flat_underline_and_powerline_are_opaque_over_the_whole_bar() {
        let groups = [Group { kind: GroupKind::Clock, start: 3, end: 9, hue: None }];
        let mut out = Vec::new();
        for style in [BarStyle::Flat, BarStyle::Underline, BarStyle::Powerline] {
            opaque_rects(style, &groups, &GEOMETRY, &mut out);
            assert_eq!(out, [Rect { x: 0, y: 0, width: 1280, height: 22 }], "{style:?}");
        }
        let scaled = BarGeometry { width: 960, height: 30, advance: 16.8, scale: 2, split: u16::MAX, centred: false };
        opaque_rects(BarStyle::Flat, &groups, &scaled, &mut out);
        assert_eq!(out, [Rect { x: 0, y: 0, width: 960, height: 30 }], "logical px, not physical");
    }

    /// Floating claims its rounded bar without the corners, in logical px; `geometry.height`
    /// is the bar alone, so the shadow below it is never claimed.
    #[test]
    fn floating_claims_its_bar_without_the_corners_and_never_the_shadow() {
        let mut out = Vec::new();
        let want = [Rect { x: 10, y: 0, width: 1248, height: 22 }, Rect { x: 0, y: 10, width: 1268, height: 2 }];
        opaque_rects(
            BarStyle::Floating,
            &[],
            &BarGeometry { width: 1268, height: 22, advance: 8.4, scale: 1, split: u16::MAX, centred: false },
            &mut out,
        );
        assert_eq!(out, want, "radius 10");
        opaque_rects(
            BarStyle::Floating,
            &[],
            &BarGeometry { width: 1268, height: 22, advance: 16.8, scale: 2, split: u16::MAX, centred: false },
            &mut out,
        );
        assert_eq!(out, want, "logical px at scale 2");
        opaque_rects(
            BarStyle::Floating,
            &[],
            &BarGeometry { width: 12, height: 22, advance: 8.4, scale: 1, split: u16::MAX, centred: false },
            &mut out,
        );
        assert_eq!(out, [Rect { x: 0, y: 6, width: 12, height: 10 }], "a bar too narrow for its radius: what is left");
    }

    /// Halo claims its band, 4 px in from the top and the sides, without the corners; never its
    /// glow or its shadow.
    #[test]
    fn halo_claims_its_band_inside_its_glow() {
        let mut out = Vec::new();
        let want = [Rect { x: 14, y: 4, width: 1248, height: 22 }, Rect { x: 4, y: 14, width: 1268, height: 2 }];
        opaque_rects(
            BarStyle::Halo,
            &[],
            &BarGeometry { width: 1276, height: 22, advance: 8.4, scale: 1, split: u16::MAX, centred: false },
            &mut out,
        );
        assert_eq!(out, want, "the surface is 8 px wider than the band");
        opaque_rects(
            BarStyle::Halo,
            &[],
            &BarGeometry { width: 1276, height: 22, advance: 16.8, scale: 2, split: u16::MAX, centred: false },
            &mut out,
        );
        assert_eq!(out, want, "logical px at scale 2");
    }

    /// Islands claim their blocks, inset, without the rounded corners; in
    /// logical px at every scale; nothing without a block.
    #[test]
    fn islands_claim_their_blocks_without_the_corners() {
        let groups = [Group { kind: GroupKind::Clock, start: 10, end: 20, hue: None }];
        // Cells 10..20 at 8 px: x 80..160; rows 2..20; radius 8.
        let want = [Rect { x: 88, y: 2, width: 64, height: 18 }, Rect { x: 80, y: 10, width: 80, height: 2 }];
        let mut out = Vec::new();
        opaque_rects(
            BarStyle::Islands,
            &groups,
            &BarGeometry { width: 1280, height: 22, advance: 8.0, scale: 1, split: u16::MAX, centred: false },
            &mut out,
        );
        assert_eq!(out, want);
        opaque_rects(
            BarStyle::Islands,
            &groups,
            &BarGeometry { width: 640, height: 22, advance: 16.0, scale: 2, split: u16::MAX, centred: false },
            &mut out,
        );
        assert_eq!(out, want, "logical px at scale 2");
        opaque_rects(BarStyle::Islands, &[], &GEOMETRY, &mut out);
        assert_eq!(out, [], "no block, nothing claimed");
        // A block narrower than its corners: the fitted radius, never a negative or a corner claimed.
        let narrow = [Group { kind: GroupKind::Clock, start: 10, end: 12, hue: None }];
        opaque_rects(
            BarStyle::Islands,
            &narrow,
            &BarGeometry { width: 1280, height: 22, advance: 8.0, scale: 1, split: u16::MAX, centred: false },
            &mut out,
        );
        // Cells 10..12: x 80..96, radius min(8, 16 / 2, 18 / 2) = 8: no straight top edge left.
        assert_eq!(out, [Rect { x: 80, y: 10, width: 16, height: 2 }]);
    }

    /// Ghost is a veil over the wallpaper: no opaque pixel, whatever it holds.
    #[test]
    fn ghost_claims_no_opaque_region() {
        let groups = [Group { kind: GroupKind::Clock, start: 10, end: 20, hue: None }];
        let mut out = vec![Rect { x: 1, y: 1, width: 1, height: 1 }];
        for scale in [1, 2] {
            let geometry = BarGeometry { width: 1280, height: 22, advance: 8.0 * scale as f32, scale, split: u16::MAX, centred: false };
            opaque_rects(BarStyle::Ghost, &groups, &geometry, &mut out);
            assert_eq!(out, [], "scale {scale}");
        }
    }

    /// `opaque_rects` reuses `out`: no allocation per frame once it held a bar's rects.
    #[test]
    fn the_opaque_rects_reuse_their_vector() {
        let mut out = Vec::new();
        opaque_rects(BarStyle::Flat, &[], &GEOMETRY, &mut out);
        let (ptr, cap) = (out.as_ptr(), out.capacity());
        for _ in 0..10 {
            opaque_rects(BarStyle::Underline, &[], &GEOMETRY, &mut out);
        }
        assert_eq!((out.as_ptr(), out.capacity()), (ptr, cap));
    }

    #[test]
    fn cells_become_whole_logical_px_inside_them() {
        let g = BarGeometry { width: 100, height: 22, advance: 8.4, scale: 1, split: u16::MAX, centred: false };
        assert_eq!((g.edge(0), g.edge(1), g.edge(5)), (0, 8, 42));
        assert_eq!(g.inside(1, 5), (8, 42));
        let g2 = BarGeometry { width: 100, height: 22, advance: 16.9, scale: 2, split: u16::MAX, centred: false };
        // Physical 17 and 85: logical 8.5 and 42.5, shrunk to 9 and 42.
        assert_eq!((g2.edge(1), g2.edge(5)), (17, 85));
        assert_eq!(g2.inside(1, 5), (9, 42));
        assert_eq!(g2.inside(5, 5), (43, 43), "an empty run stays empty, never negative");
    }

    #[test]
    fn active_runs_are_the_active_workspace_cells() {
        let c = |style| Cell { ch: ' ', style };
        let cells = [c(Style::NORMAL), c(Style::ACTIVE), c(Style::ACTIVE), c(Style::URGENT), c(Style::ACTIVE)];
        assert_eq!(active_runs(&cells).collect::<Vec<_>>(), [(1, 3), (4, 5)]);
        assert_eq!(active_runs(&[]).count(), 0);
    }
}
