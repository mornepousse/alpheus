//! The `powerline-round` pass: `powerline`'s blocks joined by half-discs, not arrows. It is
//! starship's round separator, drawn here rather than taken from a Nerd Font.
//!
//! - Every block is full height and filled with its hue, `pill_bg` or `raised` alternating
//!   from the workspaces when it has none (`blocks::round_fill`); the free cell between two blocks of one side takes the next block's
//!   fill, as in `powerline`.
//! - Every join gets a cap: a half-ellipse as tall as the band whose flat side stands on the edge
//!   of the block it comes from and which bulges toward the centre, over the next block (left side
//!   bulges right, right side left). Its depth is half the band height, cut short where the next
//!   block ends (or, with none behind, where the next group begins), so a cap never reaches a
//!   third block.
//! - The edge is anti-aliased by the signed distance to the ellipse, as `arrow_coverage` does for
//!   the arrow.

use super::super::background::Background;
use super::blocks::{Px, block_fill, block_x, fill_px, opaque, over};
use super::powerline::{Point, base, joints};
use crate::layout::grid::group::Group;
use crate::paint::background::cell_edge;
use alpheus_common::theme::rgb::Rgb;
use alpheus_common::theme::roles::Roles;

/// Coverage (0.0..=1.0) at (x, y) of the half-ellipse whose flat side is x = 0, bulging toward
/// +x with half-axes `rx` (along x) and `h / 2` (the band). The signed distance to the ellipse,
/// first order (`(f - 1) / |grad f|` with `f` the ellipse's implicit function), plus one half,
/// clamped; nothing on the flat side's far half-plane.
pub(crate) fn cap_coverage(x: f32, y: f32, rx: f32, h: f32) -> f32 {
    let ry = h / 2.0;
    if rx <= 0.0 || ry <= 0.0 || x < 0.0 {
        return 0.0;
    }
    let dy = y - ry;
    let f = ((x / rx).powi(2) + (dy / ry).powi(2)).sqrt();
    if f == 0.0 {
        return 1.0;
    }
    let grad = ((x / (rx * rx)).powi(2) + (dy / (ry * ry)).powi(2)).sqrt() / f;
    (0.5 - (f - 1.0) / grad).clamp(0.0, 1.0)
}

/// The cap standing on the pixel column `flat`, bulging by at most `room` px, in `ink`, blended
/// over what is there.
fn cap(px: &mut [u8], width: u32, height: u32, flat: u32, point: Point, room: u32, ink: Rgb) {
    let rx = room.min(height / 2);
    let src = opaque(ink);
    for k in 0..rx {
        let xx = match point {
            Point::Right => flat + k,
            Point::Left => match flat.checked_sub(k + 1) {
                Some(x) => x,
                None => break,
            },
        };
        if xx >= width {
            break;
        }
        for yy in 0..height {
            let c = (cap_coverage(k as f32 + 0.5, yy as f32 + 0.5, rx as f32, height as f32) * 255.0).round() as u8;
            if c == 0 {
                continue;
            }
            let o = (yy as usize * width as usize + xx as usize) * 4;
            if let Some(d) = px.get_mut(o..o + 4) {
                let p: Px = over(src, [d[0], d[1], d[2], d[3]], c);
                d.copy_from_slice(&p);
            }
        }
    }
}

/// How far a cap standing on `flat` may bulge: to the far edge of the block behind the join, or
/// to the next group (the bar's edge with none) when nothing lies behind it.
fn room(groups: &[Group], advance: f32, width: u32, from: usize, point: Point, under: Option<usize>) -> u32 {
    let g = &groups[from];
    match point {
        Point::Right => {
            let flat = block_x(g, advance).1;
            let limit = match under {
                Some(n) => block_x(&groups[n], advance).1,
                None => groups.iter().filter(|n| n.start > g.end).map(|n| block_x(n, advance).0).min().unwrap_or(width),
            };
            limit.saturating_sub(flat)
        }
        Point::Left => {
            let flat = block_x(g, advance).0;
            let limit = match under {
                Some(n) => block_x(&groups[n], advance).0,
                None => groups.iter().filter(|n| n.end < g.start).map(|n| block_x(n, advance).1).max().unwrap_or(0),
            };
            flat.saturating_sub(limit)
        }
    }
}

/// Background pass of `powerline-round`: the band opaque `bar_bg`, every block in its fill, the
/// joint cells in the next block's fill, then the caps over all of it.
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
        let g = &bg.groups[j.from];
        let flat = match j.point {
            Point::Right => block_x(g, advance).1,
            Point::Left => block_x(g, advance).0,
        };
        cap(px, width, height, flat, j.point, room(bg.groups, advance, width, j.from, j.point, j.under), fill_of(j.from));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[expect(clippy::float_cmp, reason = "at these sample points the coverage is 0, 1/2 or 1, exact in binary, and the symmetry is exact")]
    fn cap_coverage_is_full_inside_half_on_the_edge_and_none_behind() {
        let (rx, h) = (10.0, 20.0);
        assert_eq!(cap_coverage(0.5, 10.0, rx, h), 1.0, "by the flat side, on the axis");
        assert_eq!(cap_coverage(10.0, 10.0, rx, h), 0.5, "the tip, half-way");
        assert_eq!(cap_coverage(9.9, 0.5, rx, h), 0.0, "beyond the arc");
        assert_eq!(cap_coverage(-0.5, 10.0, rx, h), 0.0, "behind the flat side");
        let (a, b) = (cap_coverage(4.0, 3.0, rx, h), cap_coverage(4.0, h - 3.0, rx, h));
        assert_eq!(a, b, "symmetric about the axis");
    }

    #[test]
    #[expect(clippy::float_cmp, reason = "a degenerate cap returns the constant 0.0")]
    fn a_degenerate_cap_covers_nothing() {
        assert_eq!(cap_coverage(0.5, 0.5, 0.0, 20.0), 0.0);
        assert_eq!(cap_coverage(0.5, 0.5, 10.0, 0.0), 0.0);
    }
}
