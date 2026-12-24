//! Rounding a block's corners onto what lies outside it, in premultiplied ARGB8888 pixels.

use alpheus_paint::masks::corner_mask::CornerMask;
use alpheus_paint::pixels::fill_rect as fill_px;

/// A premultiplied ARGB8888 pixel in wl_shm byte order: B, G, R, A.
pub type Px = [u8; 4];

/// Fully transparent.
pub const CLEAR: Px = [0, 0, 0, 0];

/// The logical radius a block `w` × `h` physical px can take at `scale`: `radius`, or less when
/// the block is too small for it (0 for a degenerate block).
pub fn fitted_radius(radius: u32, w: u32, h: u32, scale: i32) -> u32 {
    let e = scale.max(1) as u32;
    let d = e.saturating_mul(2);
    radius.min(w / d).min(h / d)
}

/// `src` with coverage `cov` (0..=255) over `dst`, both premultiplied: a per-channel mix.
pub fn over(src: Px, dst: Px, cov: u8) -> Px {
    let k = u32::from(cov);
    let f = |s: u8, d: u8| ((u32::from(s) * k + u32::from(d) * (255 - k) + 127) / 255) as u8;
    [f(src[0], dst[0]), f(src[1], dst[1]), f(src[2], dst[2]), f(src[3], dst[3])]
}

/// A corner pixel: `painted` where the inner disc covers it, `ink` on the ring between the inner
/// and outer edges, `outside` beyond the outer one.
fn ring(painted: Px, ink: Px, outside: Px, outer: u8, inner: u8) -> Px {
    let (o, i) = (u32::from(outer), u32::from(inner.min(outer)));
    let f = |p: u8, k: u8, b: u8| ((u32::from(p) * i + u32::from(k) * (o - i) + u32::from(b) * (255 - o) + 127) / 255) as u8;
    [
        f(painted[0], ink[0], outside[0]),
        f(painted[1], ink[1], outside[1]),
        f(painted[2], ink[2], outside[2]),
        f(painted[3], ink[3], outside[3]),
    ]
}

/// Rounds the block x ∈ [x.0, x.1) × y ∈ [y.0, y.1) (physical px) once its inside is painted:
/// - the four corners blended toward `outside` beyond `mask`'s arc;
/// - with `border` (colour, stroke px), a ring along the edge: straight strokes and anti-aliased
///   corner rings.
///
/// A mask larger than half the block draws no corner (callers fit it: `fitted_radius`). Pixels
/// beyond the buffer are skipped, never wrapped.
#[expect(clippy::too_many_arguments, reason = "a painter's call: the pixel buffer, its size and what is drawn")]
pub fn round_block(
    px: &mut [u8],
    width: u32,
    height: u32,
    x: (u32, u32),
    y: (u32, u32),
    mask: &CornerMask,
    outside: Px,
    border: Option<(Px, u32)>,
) {
    round_corners(px, width, height, x, y, mask, outside, border, [true; 4]);
}

/// `round_block` with only the corners `corners` rounded (top left, top right, bottom left, bottom
/// right); the others stay square. Meant without a border: its straight strokes assume four
/// rounded corners.
#[expect(clippy::too_many_arguments, reason = "a painter's call: the pixel buffer, its size and what is drawn")]
pub fn round_corners(
    px: &mut [u8],
    width: u32,
    height: u32,
    x: (u32, u32),
    y: (u32, u32),
    mask: &CornerMask,
    outside: Px,
    border: Option<(Px, u32)>,
    corners: [bool; 4],
) {
    let (w, h) = (x.1.saturating_sub(x.0), y.1.saturating_sub(y.0));
    if w == 0 || h == 0 {
        return;
    }
    let r = if mask.radius <= w / 2 && mask.radius <= h / 2 { mask.radius } else { 0 };
    if let Some((ink, stroke)) = border {
        let s = stroke.min(w / 2).min(h / 2);
        fill_px(px, width, height, (x.0 + r, x.1 - r), (y.0, y.0 + s), ink);
        fill_px(px, width, height, (x.0 + r, x.1 - r), (y.1 - s, y.1), ink);
        fill_px(px, width, height, (x.0, x.0 + s), (y.0 + r, y.1 - r), ink);
        fill_px(px, width, height, (x.1 - s, x.1), (y.0 + r, y.1 - r), ink);
    }
    for cy in 0..r {
        for cx in 0..r {
            // The corner mask, top-left quarter; the other three corners mirror it.
            let (outer, inner) = (mask.outer_at(cx, cy), mask.inner_at(cx, cy));
            let at = [(x.0 + cx, y.0 + cy), (x.1 - 1 - cx, y.0 + cy), (x.0 + cx, y.1 - 1 - cy), (x.1 - 1 - cx, y.1 - 1 - cy)];
            for (&(xx, yy), _) in at.iter().zip(corners).filter(|(_, round)| *round) {
                if xx >= width || yy >= height {
                    continue;
                }
                let o = (yy as usize * width as usize + xx as usize) * 4;
                let Some(d) = px.get_mut(o..o + 4) else { continue };
                let painted = [d[0], d[1], d[2], d[3]];
                let p = match border {
                    Some((ink, _)) => ring(painted, ink, outside, outer, inner),
                    None => over(painted, outside, outer),
                };
                d.copy_from_slice(&p);
            }
        }
    }
}
