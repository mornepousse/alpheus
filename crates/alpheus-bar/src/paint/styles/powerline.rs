//! The `powerline` pass: full-height blocks joined by anti-aliased arrows.
//!
//! In detail:
//! - full-height blocks on an opaque `bar_bg`, alternating `pill_bg` and `raised` counted from the
//!   workspaces, which are on `pill_bg` (2026-10-08), or their hue under pills;
//! - between them, a one-cell arrow drawn as an analytically anti-aliased triangle in the colour
//!   of the block it comes from, never a Nerd Font glyph. Left-side blocks (ending at or before
//!   `Grid::split`) point right, from the free cell after them; right-side blocks
//!   point left, from the free cell before them.

use super::super::background::Background;
use super::blocks::{Px, block_fill, block_x, fill_px, opaque, over};
use crate::layout::grid::group::Group;
use crate::layout::grid::group_kind::GroupKind;
use crate::paint::background::cell_edge;
use alpheus_common::theme::rgb::Rgb;
use alpheus_common::theme::roles::Roles;

/// Which way an arrow points.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Point {
    Right,
    Left,
}

/// One join: the free cell `cell` next to `groups[from]`, which it points away from, and, when a
/// block of the same side lies right behind the cell, that block's index in `under`.
pub(super) struct Joint {
    pub(super) cell: u16,
    pub(super) point: Point,
    pub(super) from: usize,
    pub(super) under: Option<usize>,
}

/// Coverage (0.0..=1.0) at (x, y) of the right-pointing triangle with its base on x = 0 (from
/// y = 0 to y = h) and its tip at (w, h / 2). Each slanted edge's coverage is its signed distance
/// to the point, plus one half, clamped; the triangle's is the smaller of the two. The base is
/// pixel-aligned and needs none.
pub(crate) fn arrow_coverage(x: f32, y: f32, w: f32, h: f32) -> f32 {
    if w <= 0.0 || h <= 0.0 {
        return 0.0;
    }
    let half = h / 2.0;
    let len = (half * half + w * w).sqrt();
    let upper = (y * w - x * half) / len;
    let lower = ((h - y) * w - x * half) / len;
    (upper + 0.5).clamp(0.0, 1.0).min((lower + 0.5).clamp(0.0, 1.0))
}

/// The arrow in the cell x ∈ [x.0, x.1), the band's full height, blended over what is there.
fn arrow(px: &mut [u8], width: u32, height: u32, x: (u32, u32), point: Point, ink: Rgb) {
    let (w, h, src) = (x.1.saturating_sub(x.0) as f32, height as f32, opaque(ink));
    for yy in 0..height {
        for xx in x.0..x.1.min(width) {
            let local = (xx - x.0) as f32 + 0.5;
            let along = match point {
                Point::Right => local,
                Point::Left => w - local,
            };
            let k = (arrow_coverage(along, yy as f32 + 0.5, w, h) * 255.0).round() as u8;
            if k == 0 {
                continue;
            }
            let o = (yy as usize * width as usize + xx as usize) * 4;
            if let Some(d) = px.get_mut(o..o + 4) {
                let p: Px = over(src, [d[0], d[1], d[2], d[3]], k);
                d.copy_from_slice(&p);
            }
        }
    }
}

/// Whether no group covers cell `col`.
fn free(groups: &[Group], col: u16) -> bool {
    !groups.iter().any(|g| g.start <= col && col < g.end)
}

/// The fill of `groups[i]` before pills: `pill_bg` or `raised` by the parity of its distance to the
/// workspaces block (the first block when there is none), which is on `pill_bg`.
pub(in crate::paint) fn base(roles: &Roles, groups: &[Group], i: usize) -> Rgb {
    let anchor = groups.iter().position(|g| g.kind == GroupKind::Workspaces).unwrap_or(0);
    if i.abs_diff(anchor) % 2 == 0 { roles.pill_bg } else { roles.raised }
}

/// The joins of a bar, one per free cell. Left-side blocks (ending at or before `split`, the
/// grid's right-hand side, `Grid::split`) join after them, pointing right; right-side blocks before
/// them, pointing left. When one free cell lies between a left-side and a right-side block, the
/// first join there, the left block's, keeps it, and no block lies `under` it.
pub(super) fn joints(groups: &[Group], split: u16, columns: u16) -> impl Iterator<Item = Joint> + '_ {
    let mut last = None;
    groups.iter().enumerate().filter_map(move |(from, g)| {
        let left = g.end <= split;
        let (cell, point) = if left { (g.end, Point::Right) } else { (g.start.checked_sub(1)?, Point::Left) };
        if cell >= columns || !free(groups, cell) || last == Some(cell) {
            return None;
        }
        last = Some(cell);
        let under = match point {
            Point::Right => groups.iter().position(|n| n.start == cell + 1 && n.end <= split),
            Point::Left => groups.iter().position(|n| n.end == cell && n.end > split),
        };
        Some(Joint { cell, point, from, under })
    })
}

/// Background pass of `powerline`:
/// - the band opaque `bar_bg`;
/// - each group a full-height block, `pill_bg` or `raised` by the parity of its distance to the
///   workspaces block (on `pill_bg`, the first block when there is none), so neighbours always
///   differ and the active workspace's `accent_container` stands out (2026-10-08); under
///   pills, a hued block takes its first module's hue, the workspaces (no hue) stay `pill_bg`;
/// - between two blocks of one side, the free cell in the next block's fill, so no `bar_bg`
///   shows between them (the seam disappears as in i3status-rust and starship);
/// - then, every fill being down, each join's arrow in the colour of the block it comes from,
///   over what is there: the next block, or `bar_bg` for the outermost.
pub(crate) fn background(px: &mut [u8], width: u32, height: u32, advance: f32, roles: &Roles, bg: &Background, split: u16) {
    fill_px(px, width, height, (0, width), (0, height), opaque(roles.bar_bg));
    let columns = alpheus_paint::overlay::cells::columns(width, advance);
    let fill_of = |i: usize| block_fill(roles, bg, &bg.groups[i], base(roles, bg.groups, i));
    for (i, g) in bg.groups.iter().enumerate() {
        fill_px(px, width, height, block_x(g, advance), (0, height), opaque(fill_of(i)));
    }
    for j in joints(bg.groups, split, columns) {
        if let Some(n) = j.under {
            fill_px(px, width, height, (cell_edge(j.cell, advance), cell_edge(j.cell + 1, advance)), (0, height), opaque(fill_of(n)));
        }
    }
    for j in joints(bg.groups, split, columns) {
        arrow(px, width, height, (cell_edge(j.cell, advance), cell_edge(j.cell + 1, advance)), j.point, fill_of(j.from));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// W = 10, h = 20: the edges run from (0, 0) and (0, 20) to the tip (10, 10).
    #[test]
    #[expect(clippy::float_cmp, reason = "at these sample points the coverage is 0, 1/2 or 1, exact in binary, and the symmetry is exact")]
    fn arrow_coverage_is_one_inside_half_on_an_edge_and_zero_outside() {
        let (w, h) = (10.0, 20.0);
        assert_eq!(arrow_coverage(0.5, 10.0, w, h), 1.0, "by the base, on the axis");
        assert_eq!(arrow_coverage(5.5, 5.5, w, h), 0.5, "centred on the upper edge");
        assert_eq!(arrow_coverage(5.5, 14.5, w, h), 0.5, "centred on the lower edge");
        assert_eq!(arrow_coverage(9.5, 9.5, w, h), 0.5, "the tip");
        assert_eq!(arrow_coverage(9.5, 0.5, w, h), 0.0, "beyond the upper edge");
        assert_eq!(arrow_coverage(9.5, 19.5, w, h), 0.0, "beyond the lower edge");
        for (x, y) in [(2.5, 3.0), (7.5, 6.5), (4.0, 9.0)] {
            assert_eq!(arrow_coverage(x, y, w, h), arrow_coverage(x, h - y, w, h), "symmetric about the axis at ({x}, {y})");
        }
    }

    #[test]
    #[expect(clippy::float_cmp, reason = "a degenerate arrow returns the constant 0.0")]
    fn a_degenerate_arrow_covers_nothing() {
        assert_eq!(arrow_coverage(0.5, 0.5, 0.0, 20.0), 0.0);
        assert_eq!(arrow_coverage(0.5, 0.5, 10.0, 0.0), 0.0);
    }
}
