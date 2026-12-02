//! The band surfaces: how the one rounded band `floating` draws is filled and edged
//! (`Surface` of a style's parts, docs/features/themes.md "Bar styles"). Two entry points, both
//! for a `Shape::Band` bar:
//! - `fill`, the band's background, before the cell backgrounds: `bar_bg` (solid), `bar_bg` at
//!   half the opacity (ghost);
//! - `overlay`, after `floating::edges` has rounded the band and cast its shadow: an outline (ghost).
//!
//! The silhouette is `floating::edges`' corner mask; a pass never paints outside it. Nothing here
//! allocates: colours are computed per column or row.

use super::Background;
use super::blocks::{CLEAR, Px, fill_px, fitted_radius, opaque};
use super::floating::{FLOAT_RADIUS, SHADOW_ALPHA};
use alpheus_common::theme::Roles;
use alpheus_common::theme::settings::Surface;
use alpheus_paint::masks::{CornerMask, MaskCache};
use alpheus_paint::pixels::premultiplied;

/// The share of `opacity` a ghost veil keeps: the default 0.8 gives 0.4, the mockup's look.
const GHOST_VEIL: f32 = 0.5;

/// The alpha of a ghost's veil: `GHOST_VEIL × opacity`, a value that is not a number counting as 1.
pub(crate) fn veil_alpha(opacity: f32) -> u8 {
    let o = if opacity.is_nan() { 1.0 } else { opacity.clamp(0.0, 1.0) };
    (255.0 * GHOST_VEIL * o).round() as u8
}

/// The alpha of the shadow's first row: none under ghost, deeper under raised.
pub(crate) fn shadow_peak(surface: Surface) -> f32 {
    match surface {
        Surface::Ghost => 0.0,
        _ => SHADOW_ALPHA,
    }
}

/// The band's background: rows [0, band) of a `width` px buffer.
pub(crate) fn fill(px: &mut [u8], width: u32, band: u32, roles: &Roles, bg: &Background) {
    let base = roles.bar_bg;
    match bg.style.parts().surface {
        Surface::Ghost => fill_px(px, width, band, (0, width), (0, band), premultiplied(base, veil_alpha(bg.opacity))),
        _ => fill_px(px, width, band, (0, width), (0, band), opaque(base)),
    }
}

/// The overlays, over the rounded band and under the glyphs.
pub(crate) fn overlay(masks: &mut MaskCache, px: &mut [u8], width: u32, band: u32, scale: i32, roles: &Roles, bg: &Background) {
    let e = scale.max(1) as u32;
    let mask = masks.get(fitted_radius(FLOAT_RADIUS, width, band, scale), scale);
    if bg.style.parts().surface == Surface::Ghost {
        outline(px, width, band, mask, e, |_| opaque(roles.accent));
    }
}

/// The corner radius that really applies to a `width` × `band` band: the mask's, or none when the
/// band is too small for it (as `blocks::round_block` decides).
fn inset(mask: &CornerMask, width: u32, band: u32) -> u32 {
    if mask.radius <= width / 2 && mask.radius <= band / 2 { mask.radius } else { 0 }
}

/// A `stroke` px outline along the band's rounded silhouette, `ink(x)` the colour at column `x`:
/// four straight strokes between the corners, and in each corner the ring between the outer disc
/// and the disc shrunk by `stroke`. The corner pixels were faded to the outer disc by `edges`; the
/// ring keeps that fade (`painted / outer × inner`).
fn outline(px: &mut [u8], width: u32, band: u32, mask: &CornerMask, stroke: u32, ink: impl Fn(u32) -> Px) {
    let (r, s) = (inset(mask, width, band), stroke.min(width / 2).min(band / 2));
    let rows = [(0, s), (band - s, band)];
    for x in r..width.saturating_sub(r) {
        for y in rows {
            fill_px(px, width, band, (x, x + 1), y, ink(x));
        }
    }
    for x in [(0, s), (width - s, width)] {
        for xx in x.0..x.1 {
            fill_px(px, width, band, (xx, xx + 1), (r, band.saturating_sub(r)), ink(xx));
        }
    }
    for cy in 0..r {
        for cx in 0..r {
            let (outer, inner) = (u32::from(mask.outer_at(cx, cy)), u32::from(mask.shrunk_at(cx, cy, stroke).min(mask.outer_at(cx, cy))));
            for (x, y) in [(cx, cy), (width - 1 - cx, cy), (cx, band - 1 - cy), (width - 1 - cx, band - 1 - cy)] {
                let o = (y as usize * width as usize + x as usize) * 4;
                let Some(d) = px.get_mut(o..o + 4) else { continue };
                let ring = ink(x);
                let mut out = CLEAR;
                for i in 0..4 {
                    // `painted` is already `P × outer / 255`: `P × inner / 255` is `painted × inner / outer`.
                    let kept = (u32::from(d[i]) * inner + outer / 2).checked_div(outer).unwrap_or(0);
                    out[i] = (kept + (u32::from(ring[i]) * (outer - inner) + 127) / 255).min(255) as u8;
                }
                d.copy_from_slice(&out);
            }
        }
    }
}
