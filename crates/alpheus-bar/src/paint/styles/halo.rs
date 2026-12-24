//! The `halo` pass: `floating`'s band moved to its spot, and the glow around it.
//!
//! The band is painted exactly as `floating`'s, into a buffer as wide as the band
//! (`BarStyle::Halo` has `placement::HALO_INSET` logical px of room around it); `place` then moves
//! it, row by row and in place, to its spot in the surface and draws the glow in the room:
//! `accent` at alpha 0.4 along the band's rounded silhouette, falling linearly to 0 at the inset's
//! distance, under what is already painted (the corner arcs, the shadow below).
//!
//! Nothing allocates: the rows move with `copy_within`, bottom up, and the glow is computed per
//! pixel from its distance to the silhouette.

use super::blocks::fitted_radius;
use super::floating::FLOAT_RADIUS;
use alpheus_common::theme::roles::Roles;
use alpheus_paint::masks::mask_cache::MaskCache;
use alpheus_paint::pixels::premultiplied;

/// The glow's alpha right at the band's edge.
const GLOW_ALPHA: f32 = 0.4;

/// The glow's alpha at distance `d` physical px outside the silhouette (`d` ≤ 0: inside), reaching 0 at `reach`.
pub(crate) fn glow_alpha(d: f32, reach: f32) -> f32 {
    if reach <= 0.0 { 0.0 } else { GLOW_ALPHA * (1.0 - d / reach).clamp(0.0, 1.0) }
}

/// Moves a bar painted `inner_w` × `inner_h` (the band, then its shadow) from the buffer's top-left
/// corner to `inset` px from its top and sides, in a buffer `width` × `height` (`width` =
/// `inner_w` + 2 `inset`, `height` = `inner_h` + `inset`), then clears the room and draws the glow.
#[expect(clippy::too_many_arguments, reason = "a painter's call: the pixel buffer, its size and what is drawn")]
pub(crate) fn place(
    masks: &mut MaskCache,
    px: &mut [u8],
    width: u32,
    height: u32,
    inner_w: u32,
    band: u32,
    inset: u32,
    scale: i32,
    roles: &Roles,
) {
    let (w, h, i, iw) = (width as usize, height as usize, inset as usize, inner_w as usize);
    let rows = h.saturating_sub(i);
    for y in (0..rows).rev() {
        px.copy_within(y * iw * 4..(y + 1) * iw * 4, ((i + y) * w + i) * 4);
    }
    let len = px.len();
    px[..(i * w * 4).min(len)].fill(0);
    for y in i..h {
        px[(y * w) * 4..(y * w + i) * 4].fill(0);
        px[(y * w + w - i) * 4..(y + 1) * w * 4].fill(0);
    }
    let r = masks.get(fitted_radius(FLOAT_RADIUS, inner_w, band, scale), scale).radius;
    // The silhouette's half sizes and centre, then the straight part of the corners' arcs.
    let (hw, hh) = (inner_w as f32 / 2.0, band as f32 / 2.0);
    let (cx, cy) = (inset as f32 + hw, inset as f32 + hh);
    let reach = inset as f32;
    let rf = r as f32;
    for y in 0..height {
        let inside_rows = y >= inset + r && y + r < inset + band;
        for x in 0..width {
            // Inside the silhouette, nothing of the glow shows: skip the band's straight middle.
            let in_band = y >= inset && y < inset + band && x >= inset && x < inset + inner_w;
            if in_band && (inside_rows || (x >= inset + r && x + r < inset + inner_w)) {
                continue;
            }
            let qx = ((x as f32 + 0.5 - cx).abs() - (hw - rf)).max(0.0);
            let qy = ((y as f32 + 0.5 - cy).abs() - (hh - rf)).max(0.0);
            let a = (glow_alpha(qx.hypot(qy) - rf, reach) * 255.0).round() as u8;
            let o = (y as usize * w + x as usize) * 4;
            let Some(d) = px.get_mut(o..o + 4) else { continue };
            if a == 0 {
                continue;
            }
            let g = premultiplied(roles.accent, a);
            let keep = 255 - u32::from(d[3]);
            for k in 0..4 {
                d[k] = (u32::from(d[k]) + (u32::from(g[k]) * keep + 127) / 255).min(255) as u8;
            }
        }
    }
}
