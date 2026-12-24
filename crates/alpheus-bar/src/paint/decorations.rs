//! The decorations of the band styles: what is drawn around or under each group.
//!
//! The groups are those of a floating band (`Decoration` of a style's parts, docs/features/themes.md
//! "Bar styles"):
//! - `capsules`: each group a capsule in the islands rows, filled with its hue at 18 % over
//!   `bar_bg` (`pill_bg` without a hue; the full hue under pills);
//! - `wells`: the band on `pill_bg`, each group a recessed well, `bar_bg` darkened by 35 %, its top
//!   2 logical px shaded by a black gradient (the inner shadow).
//!
//! - `chips`: each group a chip on `pill_bg`, radius 6, its icon cell (the first, when it is an
//!   icon) in a square of the group's hue (`accent` without one) from the chip's left edge, the
//!   glyph inked by `blocks::on_fill`; an icon in a state (warn, error) gets no square and keeps
//!   its colour;
//! - `dots`: the icon of each hued group is not drawn; a disc of 0.4 × the band's height (whole
//!   logical px, anti-aliased) stands in its cell, in the group's hue, or the icon's state colour
//!   (warn, error); a group without a hue keeps its glyph;
//! - `dividers`: in the free cell between two adjacent groups a 1 logical px hairline in the border
//!   colour, the band's height less 6 logical px top and bottom; the group under the pointer
//!   (`Background::hovered`) is a block on `pill_bg` in the islands rows, rounded as islands are;
//! - `rails`: in the free cell before each group, a 2 logical px vertical line, 55 % of the band's
//!   height, centred, in the group's hue (`fg_dim` without one);
//! - `brackets`: in the free cells on each side of a group, a 1 logical px rounded bracket, 65 % of
//!   the band's height, its hooks a quarter circle of radius 3, in the group's hue (`fg_dim`).
//!
//! Capsules, wells and chips draw a block for every group, clip the cell backgrounds to it as `islands`
//! does, and round it with the islands radius. Every length is whole logical px. Nothing allocates.

use super::background::Background;
use super::styles::blocks::{
    MAX_INKS, OnBlock, Px, block_fill, block_x, fill_px, fitted_radius, in_state, island_radius, island_y, on_fill, opaque, over,
    round_block,
};
use super::surfaces::tint;
use crate::layout::grid::cell::Cell;
use crate::layout::grid::group::Group;
use crate::layout::grid::hue::Hue;
use crate::layout::grid::tint::Tint;
use crate::paint::background::cell_edge;
use alpheus_common::theme::rgb::Rgb;
use alpheus_common::theme::roles::Roles;
use alpheus_common::theme::settings::style::decoration::Decoration;
use alpheus_paint::masks::corner_mask::CornerMask;
use alpheus_paint::masks::mask_cache::MaskCache;

/// How much of its hue a capsule takes, over `bar_bg`.
const CAPSULE_TINT: f32 = 0.18;
/// How far a well's fill is darkened toward black.
const WELL_DARKEN: f32 = 0.35;
/// Logical px of a well's inner shadow, and its alpha on the first row.
const WELL_SHADE: u32 = 2;
const WELL_SHADE_ALPHA: f32 = 0.45;
/// Rails: logical px thick and the percentage of the band's height; brackets: the same, and the radius.
const RAIL_WIDTH: u32 = 2;
const RAIL_HEIGHT: u32 = 55;
const BRACKET_HEIGHT: u32 = 65;
const BRACKET_RADIUS: u32 = 3;
/// A chip's corner radius, logical px (capped by the islands radius on a short bar).
const CHIP_RADIUS: u32 = 6;
/// A dot's diameter, percent of the band's height (rounded to an even count of logical px).
const DOT_DIAMETER: u32 = 40;
/// A divider's inset from the band's top and bottom, logical px.
const DIVIDER_INSET: u32 = 6;

/// Whether `bg`'s style draws a block for every group through this file.
pub(crate) fn draws_blocks(bg: &Background) -> bool {
    matches!(bg.style.parts().decoration, Decoration::Capsules | Decoration::Wells | Decoration::Chips)
}

/// A well's fill: `bar_bg` darkened toward black.
pub(crate) fn well_fill(roles: &Roles) -> Rgb {
    tint(Rgb(0, 0, 0), roles.bar_bg, WELL_DARKEN)
}

/// The colour a group's block is filled with.
fn fill(roles: &Roles, bg: &Background, g: &Group) -> Rgb {
    if bg.style.parts().decoration == Decoration::Wells {
        return block_fill(roles, bg, g, well_fill(roles));
    }
    if bg.style.parts().decoration == Decoration::Chips {
        return roles.pill_bg;
    }
    let tinted = g.hue.map(|h| tint(alpheus_surface::paint::color::color(roles, roles.bar_bg, Tint::Hue(h)), roles.bar_bg, CAPSULE_TINT));
    block_fill(roles, bg, g, tinted.unwrap_or(roles.pill_bg))
}

/// The colour around the blocks: the band's.
fn around(roles: &Roles, bg: &Background) -> Rgb {
    if bg.style.parts().decoration == Decoration::Wells { roles.pill_bg } else { roles.bar_bg }
}

/// Background pass, after the band's fill: wells' lighter band, then every group's block, and
/// under chips the square of each icon.
#[expect(clippy::too_many_arguments, reason = "a painter's call: the pixel buffer, its size and what is drawn")]
pub(crate) fn background(px: &mut [u8], width: u32, band: u32, scale: i32, advance: f32, roles: &Roles, bg: &Background, cells: &[Cell]) {
    if let Some(g) = hovered(bg) {
        fill_px(px, width, band, block_x(g, advance), island_y(band, scale), opaque(roles.pill_bg));
    }
    if !draws_blocks(bg) {
        return;
    }
    fill_px(px, width, band, (0, width), (0, band), opaque(around(roles, bg)));
    let rows = island_y(band, scale);
    for g in bg.groups {
        fill_px(px, width, band, block_x(g, advance), rows, opaque(fill(roles, bg, g)));
        if bg.style.parts().decoration == Decoration::Chips
            && let Some(col) = icon_col(cells, g).filter(|&(_, c)| !in_state(c.style)).map(|(col, _)| col)
        {
            let x = (cell_edge(g.start, advance), cell_edge(col + 1, advance).min(block_x(g, advance).1));
            fill_px(px, width, band, x, rows, opaque(square(roles, g)));
        }
    }
}

/// Whether `ch` is an icon: the private use areas, where the Nerd Font keeps every module's glyph.
fn is_icon(ch: char) -> bool {
    matches!(ch, '\u{e000}'..='\u{f8ff}' | '\u{f0000}'..='\u{10fffd}')
}

/// The icon cell of `g`: its first cell with ink, when that is an icon (the column after the
/// block's pad); a group that starts with text has none.
fn icon_col(cells: &[Cell], g: &Group) -> Option<(u16, Cell)> {
    let range = cells.get(usize::from(g.start)..usize::from(g.end).min(cells.len()))?;
    let (i, c) = range.iter().enumerate().find(|(_, c)| c.ch != ' ')?;
    is_icon(c.ch).then_some((g.start + i as u16, *c))
}

/// Every icon cell of `g`, in order: the cells that hold an icon (the first cell of a glyph).
fn icon_cells<'a>(cells: &'a [Cell], g: &Group) -> impl Iterator<Item = (u16, Cell)> + 'a {
    let range = cells.get(usize::from(g.start)..usize::from(g.end).min(cells.len())).unwrap_or(&[]);
    let start = g.start;
    range.iter().enumerate().filter(|(_, c)| is_icon(c.ch)).map(move |(i, c)| (start + i as u16, *c))
}

/// A dot's colour: an icon in a state keeps its colour (states win over hues), one inked in a hue
/// of its own keeps that hue, any other takes its group's.
fn dot_ink(roles: &Roles, c: Cell, group_hue: Hue) -> Rgb {
    let tint = match c.style.fg {
        t @ Tint::Hue(_) => t,
        t if in_state(c.style) => t,
        _ => Tint::Hue(group_hue),
    };
    alpheus_surface::paint::color::color(roles, roles.bar_bg, tint)
}

/// A chip's square: the group's hue, `accent` without one.
fn square(roles: &Roles, g: &Group) -> Rgb {
    g.hue.map_or(roles.accent, |h| alpheus_surface::paint::color::color(roles, roles.bar_bg, Tint::Hue(h)))
}

/// What the text pass changes in the icon cells: under chips, the glyph on its square (its
/// `on_fill`); under dots, the glyph hidden; none elsewhere. On the stack, one entry per group at most.
pub(crate) fn icon_inks(cells: &[Cell], roles: &Roles, bg: &Background) -> ([OnBlock; MAX_INKS], usize) {
    let mut on = [OnBlock { start: 0, end: 0, ink: roles.fg, muted: roles.fg_dim, hidden: false }; MAX_INKS];
    let mut n = 0;
    let decoration = bg.style.parts().decoration;
    if matches!(decoration, Decoration::Chips | Decoration::Dots) {
        for g in bg.groups {
            if decoration == Decoration::Dots {
                // Every icon of a hued group; a group with no hue keeps its glyphs.
                if g.hue.is_none() {
                    continue;
                }
                for (col, _) in icon_cells(cells, g) {
                    if n == MAX_INKS {
                        break;
                    }
                    on[n] = OnBlock { start: col, end: col + 1, ink: roles.fg, muted: roles.fg, hidden: true };
                    n += 1;
                }
                continue;
            }
            let Some((col, c)) = icon_col(cells, g) else { continue };
            // Chips: a state's icon keeps its colour on the chip.
            if n == MAX_INKS || in_state(c.style) {
                continue;
            }
            let ink = on_fill(roles, square(roles, g));
            on[n] = OnBlock { start: col, end: col + 1, ink, muted: ink, hidden: false };
            n += 1;
        }
    }
    (on, n)
}

/// Edges pass, over the cell backgrounds and under the glyphs: capsules' and wells' blocks
/// rounded against the band (and the wells' inner shadow inside them), rails' lines and brackets'
/// strokes.
#[expect(clippy::too_many_arguments, reason = "a painter's call: the pixel buffer, its size and what is drawn")]
pub(crate) fn edges(
    masks: &mut MaskCache,
    px: &mut [u8],
    width: u32,
    band: u32,
    scale: i32,
    advance: f32,
    roles: &Roles,
    bg: &Background,
    cells: &[Cell],
) {
    match bg.style.parts().decoration {
        Decoration::Capsules | Decoration::Wells | Decoration::Chips => blocks(masks, px, width, band, scale, advance, roles, bg),
        Decoration::Rails => rails(px, width, band, scale, advance, roles, bg),
        Decoration::Brackets => brackets(masks, px, width, band, scale, advance, roles, bg),
        Decoration::Dividers => dividers(masks, px, width, band, scale, advance, roles, bg),
        Decoration::Dots => dots(masks, px, width, band, scale, advance, roles, bg, cells),
        _ => {}
    }
}

/// The ink of the strokes beside `g`: its hue, `fg_dim` without one.
fn stroke_ink(roles: &Roles, g: &Group) -> Px {
    opaque(g.hue.map_or(roles.fg_dim, |h| alpheus_surface::paint::color::color(roles, roles.bar_bg, Tint::Hue(h))))
}

/// The rows [top, bottom) of a stroke `pct` % of a `band` px tall band at `scale`, in whole logical
/// px and centred: the length first, then widened by one logical px when the centring would leave
/// an odd remainder.
fn centred(band: u32, scale: i32, pct: u32) -> (u32, u32) {
    let e = scale.max(1) as u32;
    let rows = band / e;
    let len = (rows * pct + 50) / 100;
    let len = len + (rows.saturating_sub(len) & 1);
    let top = rows.saturating_sub(len) / 2;
    (top * e, (top + len) * e)
}

/// The physical x span of cell `col`, None when it is off the buffer's left or right.
fn cell(col: i32, width: u32, advance: f32) -> Option<(u32, u32)> {
    let col = u16::try_from(col).ok()?;
    let (a, b) = (cell_edge(col, advance), cell_edge(col + 1, advance));
    (b <= width).then_some((a, b))
}

/// The group `bg.hovered` names, under `dividers` only.
fn hovered<'a>(bg: &Background<'a>) -> Option<&'a Group> {
    let start = bg.hovered.filter(|_| bg.style.parts().decoration == Decoration::Dividers)?;
    bg.groups.iter().find(|g| g.start == start)
}

/// Dividers: a hairline in the free cell between two adjacent groups, and the hovered group's
/// block rounded against the band.
#[expect(clippy::too_many_arguments, reason = "a painter's call: the pixel buffer, its size and what is drawn")]
fn dividers(masks: &mut MaskCache, px: &mut [u8], width: u32, band: u32, scale: i32, advance: f32, roles: &Roles, bg: &Background) {
    let e = scale.max(1) as u32;
    if band > 2 * DIVIDER_INSET * e {
        let rows = (DIVIDER_INSET * e, band - DIVIDER_INSET * e);
        let ink = opaque(roles.border_over(roles.bar_bg));
        for pair in bg.groups.windows(2) {
            if pair[1].start != pair[0].end + 1 {
                continue; // not neighbours: the free space between the sides is no joint
            }
            let Some((a, b)) = cell(i32::from(pair[0].end), width, advance) else { continue };
            let x = a + (b - a).saturating_sub(e) / 2;
            fill_px(px, width, band, (x, x + e), rows, ink);
        }
    }
    if let Some(g) = hovered(bg) {
        let x = block_x(g, advance);
        let (top, bottom) = island_y(band, scale);
        let mask = masks.get(fitted_radius(island_radius(band / e), x.1.saturating_sub(x.0), bottom - top, scale), scale);
        round_block(px, width, band, x, (top, bottom), mask, opaque(roles.bar_bg), None);
    }
}

/// Dots: a disc in each hued group's icon cell, in the group's hue or, for an icon in a state, its
/// colour (states win over hues); the glyph itself is hidden by `icon_inks`.
#[expect(clippy::too_many_arguments, reason = "a painter's call: the pixel buffer, its size and what is drawn")]
fn dots(
    masks: &mut MaskCache,
    px: &mut [u8],
    width: u32,
    band: u32,
    scale: i32,
    advance: f32,
    roles: &Roles,
    bg: &Background,
    cells: &[Cell],
) {
    let e = scale.max(1) as u32;
    // Even logical diameter: four quarter masks make the disc.
    let radius = ((band / e * DOT_DIAMETER + 100) / 200).max(1);
    let mask = masks.get(radius, scale);
    let r = mask.radius;
    for g in bg.groups {
        let Some(h) = g.hue else { continue };
        for (col, c) in icon_cells(cells, g) {
            let Some((a, b)) = cell(i32::from(col), width, advance) else { continue };
            let ink = dot_ink(roles, c, h);
            let (x0, y0) = (u32::midpoint(a, b) - r.min(u32::midpoint(a, b)), (band / 2).saturating_sub(r));
            for cy in 0..r {
                for cx in 0..r {
                    let cover = mask.outer_at(cx, cy);
                    for (xx, yy) in [
                        (x0 + cx, y0 + cy),
                        (x0 + 2 * r - 1 - cx, y0 + cy),
                        (x0 + cx, y0 + 2 * r - 1 - cy),
                        (x0 + 2 * r - 1 - cx, y0 + 2 * r - 1 - cy),
                    ] {
                        let o = (yy as usize * width as usize + xx as usize) * 4;
                        let Some(d) = (xx < width && yy < band).then(|| px.get_mut(o..o + 4)).flatten() else { continue };
                        let lit = over(opaque(ink), [d[0], d[1], d[2], d[3]], cover);
                        d.copy_from_slice(&lit);
                    }
                }
            }
        }
    }
}

/// Rails: before each group, a line centred in the free cell.
fn rails(px: &mut [u8], width: u32, band: u32, scale: i32, advance: f32, roles: &Roles, bg: &Background) {
    let e = scale.max(1) as u32;
    let rows = centred(band, scale, RAIL_HEIGHT);
    for g in bg.groups {
        let Some((a, b)) = cell(i32::from(g.start) - 1, width, advance) else { continue };
        let x = a + (b - a).saturating_sub(RAIL_WIDTH * e) / 2;
        fill_px(px, width, band, (x, x + RAIL_WIDTH * e), rows, stroke_ink(roles, g));
    }
}

/// Brackets: a `(` in the free cell before each group and a `)` in the one after it.
#[expect(clippy::too_many_arguments, reason = "a painter's call: the pixel buffer, its size and what is drawn")]
fn brackets(masks: &mut MaskCache, px: &mut [u8], width: u32, band: u32, scale: i32, advance: f32, roles: &Roles, bg: &Background) {
    let rows = centred(band, scale, BRACKET_HEIGHT);
    let mask = masks.get(BRACKET_RADIUS, scale);
    for g in bg.groups {
        let ink = stroke_ink(roles, g);
        if let Some((a, b)) = cell(i32::from(g.start) - 1, width, advance) {
            bracket(px, width, band, u32::midpoint(a, b), rows, mask, ink, false);
        }
        if let Some((a, b)) = cell(i32::from(g.end), width, advance) {
            bracket(px, width, band, u32::midpoint(a, b), rows, mask, ink, true);
        }
    }
}

/// One bracket whose vertical stroke is the `mask.stroke` px column at `x`: the stroke between the
/// two arcs, an arc at each end bending toward the group (right for `(`, left for `)`).
#[expect(clippy::too_many_arguments, reason = "a painter's call: the pixel buffer, its size and what is drawn")]
fn bracket(px: &mut [u8], width: u32, band: u32, x: u32, rows: (u32, u32), mask: &CornerMask, ink: Px, closing: bool) {
    let (s, r) = (mask.stroke, mask.radius);
    if rows.1.saturating_sub(rows.0) < 2 * r {
        return;
    }
    fill_px(px, width, band, (x, x + s), (rows.0 + r, rows.1 - r), ink);
    for cy in 0..r {
        for cx in 0..r {
            let cover = mask.outer_at(cx, cy).saturating_sub(mask.inner_at(cx, cy));
            let xx = if closing { (x + s).saturating_sub(1 + cx) } else { x + cx };
            for y in [rows.0 + cy, rows.1 - 1 - cy] {
                let o = (y as usize * width as usize + xx as usize) * 4;
                let Some(d) = (xx < width && y < band).then(|| px.get_mut(o..o + 4)).flatten() else { continue };
                let lit = over(ink, [d[0], d[1], d[2], d[3]], cover);
                d.copy_from_slice(&lit);
            }
        }
    }
}

/// Capsules', wells' and chips' blocks.
#[expect(clippy::too_many_arguments, reason = "a painter's call: the pixel buffer, its size and what is drawn")]
fn blocks(masks: &mut MaskCache, px: &mut [u8], width: u32, band: u32, scale: i32, advance: f32, roles: &Roles, bg: &Background) {
    let e = scale.max(1) as u32;
    let radius = island_radius(band / e);
    let radius = if bg.style.parts().decoration == Decoration::Chips { radius.min(CHIP_RADIUS) } else { radius };
    let (top, bottom) = island_y(band, scale);
    let wells = bg.style.parts().decoration == Decoration::Wells;
    for g in bg.groups {
        let x = block_x(g, advance);
        let mask = masks.get(fitted_radius(radius, x.1.saturating_sub(x.0), bottom - top, scale), scale);
        round_block(px, width, band, x, (top, bottom), mask, opaque(around(roles, bg)), None);
        if wells {
            let r = if mask.radius <= (x.1.saturating_sub(x.0)) / 2 && mask.radius <= (bottom - top) / 2 { mask.radius } else { 0 };
            shade(px, width, band, x, top, WELL_SHADE * e, r, |cx, cy| if r == 0 { 255 } else { mask.outer_at(cx, cy) });
        }
    }
}

/// `rows` rows of black from `top` down over a block spanning `x`, alpha falling linearly from
/// `WELL_SHADE_ALPHA` to 0 and scaled by `cover(cx, cy)` (the corner mask's coverage) within `r`
/// px of the block's sides, so a rounded corner is not shaded outside its arc.
#[expect(clippy::too_many_arguments, reason = "a painter's call: the pixel buffer, its size and what is drawn")]
fn shade(px: &mut [u8], width: u32, band: u32, x: (u32, u32), top: u32, rows: u32, r: u32, cover: impl Fn(u32, u32) -> u8) {
    for k in 0..rows.min(band.saturating_sub(top)) {
        let alpha = WELL_SHADE_ALPHA * (1.0 - k as f32 / rows as f32);
        for xx in x.0..x.1.min(width) {
            let c = if k < r && xx < x.0 + r {
                cover(xx - x.0, k)
            } else if k < r && xx + r >= x.1 {
                cover(x.1 - 1 - xx, k)
            } else {
                255
            };
            let o = ((top + k) as usize * width as usize + xx as usize) * 4;
            let Some(d) = px.get_mut(o..o + 4) else { continue };
            // Black over the pixel, premultiplied: the colour keeps its share, the alpha rises.
            let a = alpha * f32::from(c) / 255.0;
            let keep = 1.0 - a;
            let out: Px = [
                (f32::from(d[0]) * keep).round() as u8,
                (f32::from(d[1]) * keep).round() as u8,
                (f32::from(d[2]) * keep).round() as u8,
                d[3],
            ];
            d.copy_from_slice(&out);
        }
    }
}
