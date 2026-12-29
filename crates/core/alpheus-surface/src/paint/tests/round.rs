//! Tests of the corner rounding: coverage, translucent bars and blocks too small for their corners.

use crate::paint::round::*;
use alpheus_common::theme::rgb::Rgb;
use alpheus_paint::masks::mask_cache::MaskCache;
use alpheus_paint::pixels::fill_rect as fill_px;
use alpheus_paint::pixels::premultiplied;

#[test]
fn over_mixes_premultiplied_pixels_by_coverage() {
    assert_eq!(over([255, 255, 255, 255], CLEAR, 255), [255, 255, 255, 255]);
    assert_eq!(over([255, 255, 255, 255], CLEAR, 0), CLEAR);
    assert_eq!(over([200, 100, 0, 255], CLEAR, 128), [100, 50, 0, 128]);
    assert_eq!(over([0, 0, 0, 255], [200, 200, 200, 255], 128), [100, 100, 100, 255], "opaque over opaque stays opaque");
}

fn rgba(px: &[u8], w: u32, x: u32, y: u32) -> Px {
    let o = ((y * w + x) * 4) as usize;
    [px[o], px[o + 1], px[o + 2], px[o + 3]]
}

/// A block rounded toward a transparent bar: its four corners transparent, its arcs partly
/// covered, its straight edges and inside its own pixel, premultiplied; at scales 1 and 2.
#[test]
fn a_rounded_block_has_transparent_corners_and_an_opaque_inside() {
    for e in [1u32, 2] {
        let mut cache = MaskCache::default();
        let m = cache.get(8, e as i32);
        let (w, h) = (40 * e, 22 * e);
        let pill = premultiplied(Rgb(10, 200, 30), 255);
        let mut px = vec![0u8; (w * h * 4) as usize];
        fill_px(&mut px, w, h, (0, w), (0, h), pill);
        round_block(&mut px, w, h, (0, w), (0, h), m, CLEAR, None);
        for (x, y) in [(0, 0), (w - 1, 0), (0, h - 1), (w - 1, h - 1)] {
            assert_eq!(rgba(&px, w, x, y), CLEAR, "corner ({x}, {y}) at scale {e}");
        }
        assert_eq!(rgba(&px, w, w / 2, h / 2), pill, "inside");
        assert_eq!(rgba(&px, w, w / 2, 0), pill, "the straight top edge");
        assert_eq!(rgba(&px, w, 0, h / 2), pill, "the straight left edge");
        let arc = (0..8 * e).map(|i| rgba(&px, w, i, i)[3]).find(|a| *a > 0 && *a < 255);
        assert!(arc.is_some(), "an anti-aliased arc at scale {e}");
        let a = rgba(&px, w, 2 * e, 2 * e);
        assert!(a[0] <= a[3] && a[1] <= a[3] && a[2] <= a[3], "premultiplied: {a:?}");
    }
}

/// Toward a translucent `outside` (a half-clear colour): a corner pixel the disc fully covers is
/// the block's own, never the bar showing through (no corner squares); one beyond the arc is the
/// bar.
#[test]
fn a_block_rounded_toward_a_translucent_bar_has_no_corner_squares() {
    for e in [1u32, 2] {
        let mut cache = MaskCache::default();
        let m = cache.get(8, e as i32);
        let (w, h) = (40 * e, 22 * e);
        let (pill, glass) = (premultiplied(Rgb(10, 200, 30), 255), premultiplied(Rgb(200, 100, 50), 128));
        let mut px = vec![0u8; (w * h * 4) as usize];
        fill_px(&mut px, w, h, (0, w), (0, h), pill);
        round_block(&mut px, w, h, (0, w), (0, h), m, glass, None);
        assert_eq!(rgba(&px, w, 0, 0), glass, "scale {e}: beyond the arc, the bar");
        let r = m.radius;
        let full: Vec<_> = (0..r).flat_map(|y| (0..r).map(move |x| (x, y))).filter(|&(x, y)| m.outer_at(x, y) == 255).collect();
        assert!(!full.is_empty(), "scale {e}: the corner has fully covered pixels");
        for (x, y) in full {
            for (xx, yy) in [(x, y), (w - 1 - x, y), (x, h - 1 - y), (w - 1 - x, h - 1 - y)] {
                assert_eq!(rgba(&px, w, xx, yy), pill, "scale {e}: corner pixel ({xx}, {yy}) fully covered");
            }
        }
    }
}

/// A block narrower or lower than twice the radius gets no corner (callers fit the radius,
/// `fitted_radius`); a fill past the buffer is clipped, never a panic.
#[test]
fn a_block_too_small_for_its_corners_is_left_square() {
    let mut cache = MaskCache::default();
    let m = cache.get(8, 1);
    let (w, h) = (40u32, 22u32);
    let pill = premultiplied(Rgb(10, 200, 30), 255);
    for (x, y) in [((0, 15), (0, h)), ((0, w), (0, 15)), ((5, 5), (0, h))] {
        let mut px = vec![0u8; (w * h * 4) as usize];
        fill_px(&mut px, w, h, x, y, pill);
        let before = px.clone();
        round_block(&mut px, w, h, x, y, m, CLEAR, None);
        assert!(px == before, "{x:?} {y:?}");
    }
    let mut px = vec![9u8; (w * h * 4) as usize];
    fill_px(&mut px, w, h, (35, 99), (20, 99), pill);
    assert_eq!(rgba(&px, w, 39, 21), pill, "clipped, no panic");
}

/// A block too small for the radius takes the largest that fits; a degenerate one none.
#[test]
fn fitted_radius_shrinks_to_the_block() {
    assert_eq!(fitted_radius(8, 100, 44, 2), 8);
    assert_eq!(fitted_radius(8, 20, 44, 2), 5, "20 physical px at scale 2: 10 logical, radius 5");
    assert_eq!(fitted_radius(8, 0, 22, 1), 0);
    assert_eq!(fitted_radius(8, 100, 0, 1), 0);
}
