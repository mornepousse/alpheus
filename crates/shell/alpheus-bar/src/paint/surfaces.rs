//! The band surfaces: how the one rounded band `floating` draws is filled and edged.
//!
//! (`Surface` of a style's parts, docs/features/themes.md "Bar styles".) Two entry points, both
//! for a `Shape::Band` bar:
//! - `fill`, the band's background, before the cell backgrounds: `bar_bg` (solid), `bar_bg` at
//!   half the opacity (ghost), `bar_bg` tinted at both ends (fade), a vertical gradient (raised);
//! - `overlay`, after `floating::edges` has rounded the band and cast its shadow: an outline
//!   (ghost, gradient), a bottom line (stripe), a top highlight (raised).
//!
//! The silhouette is `floating::edges`' corner mask; a pass never paints outside it. Nothing here
//! allocates: colours are computed per column or row.

use super::canvas::Canvas;
use super::styles::blocks::{CLEAR, Px, fill_px, fitted_radius, opaque, over};
use super::styles::floating::{FLOAT_RADIUS, SHADOW_ALPHA};
use alpheus_common::theme::rgb::Rgb;
use alpheus_common::theme::roles::Roles;
use alpheus_common::theme::settings::style::surface::Surface;
use alpheus_paint::masks::corner_mask::CornerMask;
use alpheus_paint::masks::mask_cache::MaskCache;
use alpheus_paint::pixels::premultiplied;

/// The share of `opacity` a ghost or veil fill keeps: the default 0.8 gives 0.4, the mockup's look.
const GHOST_VEIL: f32 = 0.5;
/// The share of `opacity` a `scrim` holds at its top pixel (row 0), fading linearly to 0 at the bottom.
const SCRIM_TOP: f32 = 0.72;
/// Logical px of gradient's outline and stripe's line.
const THICK: u32 = 2;
/// The fade's tint alpha at the band's ends, and the share of the width it takes to reach 0.
const FADE_ALPHA: f32 = 0.2;
const FADE_REACH: f32 = 0.35;
/// The alpha of raised's top highlight (white), as a coverage out of 255, and of its shadow's top.
const HIGHLIGHT: u8 = 33;
const RAISED_SHADOW_ALPHA: f32 = 0.5;

/// The alpha of a ghost or veil fill: `GHOST_VEIL × opacity`, a value that is not a number counting as 1.
pub(crate) fn veil_alpha(opacity: f32) -> u8 {
    let o = if opacity.is_nan() { 1.0 } else { opacity.clamp(0.0, 1.0) };
    (255.0 * GHOST_VEIL * o).round() as u8
}

/// The top-row alpha of a `scrim` fade: `SCRIM_TOP × opacity`, fading linearly to 0 at the bottom.
pub(crate) fn scrim_alpha(opacity: f32) -> u8 {
    let o = if opacity.is_nan() { 1.0 } else { opacity.clamp(0.0, 1.0) };
    (255.0 * SCRIM_TOP * o).round() as u8
}

/// Full-width (`Shape::Full`) background pass: opaque `bar_bg`, borderless `veil`, or top-down `scrim`.
pub(crate) fn fill_full(c: &mut Canvas<'_>) {
    let (width, band, roles, bg) = (c.width(), c.band(), c.roles(), c.bg());
    let px = c.px();
    let base = roles.bar_bg;
    match bg.style.parts().surface {
        Surface::Scrim => {
            let top = f32::from(scrim_alpha(bg.opacity));
            let last = band.saturating_sub(1).max(1) as f32;
            for y in 0..band {
                let a = (top * (1.0 - y as f32 / last)).round().clamp(0.0, 255.0) as u8;
                fill_px(px, width, band, (0, width), (y, y + 1), premultiplied(base, a));
            }
        }
        Surface::Veil => fill_px(px, width, band, (0, width), (0, band), premultiplied(base, veil_alpha(bg.opacity))),
        _ => fill_px(px, width, band, (0, width), (0, band), opaque(base)),
    }
}

/// The alpha of the shadow's first row: none under ghost, deeper under raised.
pub(crate) fn shadow_peak(surface: Surface) -> f32 {
    match surface {
        Surface::Ghost => 0.0,
        Surface::Raised => RAISED_SHADOW_ALPHA,
        _ => SHADOW_ALPHA,
    }
}

/// `c` at alpha `a` (0..=1) over `base`.
pub(crate) fn tint(c: Rgb, base: Rgb, a: f32) -> Rgb {
    let m = |c: u8, b: u8| (f32::from(c) * a + f32::from(b) * (1.0 - a)).round() as u8;
    Rgb(m(c.0, base.0), m(c.1, base.1), m(c.2, base.2))
}

/// The band's background: rows [0, band) of a `width` px buffer.
pub(crate) fn fill(c: &mut Canvas<'_>) {
    let (width, band, roles, bg) = (c.width(), c.band(), c.roles(), c.bg());
    let px = c.px();
    let base = roles.bar_bg;
    match bg.style.parts().surface {
        Surface::Ghost => fill_px(px, width, band, (0, width), (0, band), premultiplied(base, veil_alpha(bg.opacity))),
        Surface::Fade => {
            let reach = (width as f32 * FADE_REACH).max(1.0);
            for x in 0..width {
                let fall = |d: u32| FADE_ALPHA * (1.0 - d as f32 / reach).max(0.0);
                let left = tint(roles.hues.purple, base, fall(x));
                let c = tint(roles.hues.blue, left, fall(width - 1 - x));
                fill_px(px, width, band, (x, x + 1), (0, band), opaque(c));
            }
        }
        Surface::Raised => {
            let last = band.saturating_sub(1).max(1) as f32;
            for y in 0..band {
                let c = tint(base, roles.raised, y as f32 / last);
                fill_px(px, width, band, (0, width), (y, y + 1), opaque(c));
            }
        }
        _ => fill_px(px, width, band, (0, width), (0, band), opaque(base)),
    }
}

/// The colour of gradient's outline at column `x` of `width`: purple at the left end through blue
/// in the middle to cyan at the right end, a linear run each half.
fn run(roles: &Roles, x: u32, width: u32) -> Rgb {
    let t = x as f32 / width.saturating_sub(1).max(1) as f32;
    if t < 0.5 { tint(roles.hues.blue, roles.hues.purple, 2.0 * t) } else { tint(roles.hues.cyan, roles.hues.blue, 2.0 * t - 1.0) }
}

/// The overlays, over the rounded band and under the glyphs.
pub(crate) fn overlay(masks: &mut MaskCache, c: &mut Canvas<'_>) {
    let (width, band, scale, roles, bg) = (c.width(), c.band(), c.scale(), c.roles(), c.bg());
    let px = c.px();
    let e = scale.max(1) as u32;
    let mask = masks.get(fitted_radius(FLOAT_RADIUS, width, band, scale), scale);
    match bg.style.parts().surface {
        Surface::Ghost => outline(px, width, band, mask, e, |_| opaque(roles.accent)),
        Surface::Gradient => outline(px, width, band, mask, THICK * e, |x| opaque(run(roles, x, width))),
        Surface::Stripe => {
            let (r, s) = (inset(mask, width, band), (THICK * e).min(band / 2));
            fill_px(px, width, band, (r, width.saturating_sub(r)), (band - s, band), opaque(roles.accent));
        }
        Surface::Raised => {
            let r = inset(mask, width, band);
            for y in 0..e.min(band) {
                for x in r..width.saturating_sub(r) {
                    let o = (y as usize * width as usize + x as usize) * 4;
                    if let Some(d) = px.get_mut(o..o + 4) {
                        let lit = over([255, 255, 255, 255], [d[0], d[1], d[2], d[3]], HIGHLIGHT);
                        d.copy_from_slice(&lit);
                    }
                }
            }
        }
        _ => {}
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
