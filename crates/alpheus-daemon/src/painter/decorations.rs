//! The decorations of the band styles: what is drawn around or under each group of a floating
//! band (`Decoration` of a style's parts, docs/features/themes.md "Bar styles"):
//! - `capsules`: each group a capsule in the islands rows, filled with its hue at 18 % over
//!   `bar_bg` (`pill_bg` without a hue; the full hue under pills);
//! - `wells`: the band on `pill_bg`, each group a recessed well, `bar_bg` darkened by 35 %, its top
//!   2 logical px shaded by a black gradient (the inner shadow).
//!
//! Both draw a block for every group, clip the cell backgrounds to it as `islands` does, and round
//! it with the islands radius. Nothing allocates.

use super::Background;
use super::blocks::{Px, block_fill, block_x, fill_px, fitted_radius, island_radius, island_y, opaque, round_block};
use super::surfaces::tint;
use crate::grid::{Group, Tint};
use alpheus_common::theme::settings::Decoration;
use alpheus_common::theme::{Rgb, Roles};
use alpheus_paint::masks::MaskCache;

/// How much of its hue a capsule takes, over `bar_bg`.
const CAPSULE_TINT: f32 = 0.18;
/// How far a well's fill is darkened toward black.
const WELL_DARKEN: f32 = 0.35;
/// Logical px of a well's inner shadow, and its alpha on the first row.
const WELL_SHADE: u32 = 2;
const WELL_SHADE_ALPHA: f32 = 0.45;

/// Whether `bg`'s style draws a block for every group through this file.
pub(crate) fn draws_blocks(bg: &Background) -> bool {
    matches!(bg.style.parts().decoration, Decoration::Capsules | Decoration::Wells)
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
    let tinted = g.hue.map(|h| tint(super::color(roles, roles.bar_bg, Tint::Hue(h)), roles.bar_bg, CAPSULE_TINT));
    block_fill(roles, bg, g, tinted.unwrap_or(roles.pill_bg))
}

/// The colour around the blocks: the band's.
fn around(roles: &Roles, bg: &Background) -> Rgb {
    if bg.style.parts().decoration == Decoration::Wells { roles.pill_bg } else { roles.bar_bg }
}

/// Background pass, after the band's fill: wells' lighter band, then every group's block.
pub(crate) fn background(px: &mut [u8], width: u32, band: u32, scale: i32, advance: f32, roles: &Roles, bg: &Background) {
    if !draws_blocks(bg) {
        return;
    }
    fill_px(px, width, band, (0, width), (0, band), opaque(around(roles, bg)));
    let rows = island_y(band, scale);
    for g in bg.groups {
        fill_px(px, width, band, block_x(g, advance), rows, opaque(fill(roles, bg, g)));
    }
}

/// Edges pass, over the cell backgrounds and under the glyphs: each block rounded against the
/// band, and the wells' inner shadow inside the rounded shape.
#[allow(clippy::too_many_arguments)]
pub(crate) fn edges(masks: &mut MaskCache, px: &mut [u8], width: u32, band: u32, scale: i32, advance: f32, roles: &Roles, bg: &Background) {
    if !draws_blocks(bg) {
        return;
    }
    let e = scale.max(1) as u32;
    let radius = island_radius(band / e);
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
#[allow(clippy::too_many_arguments)]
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
