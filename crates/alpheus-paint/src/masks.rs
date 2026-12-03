//! The anti-aliased corner masks of rounded shapes, cached per radius and scale (a few hundred bytes each).

/// The largest corner radius a mask is made for, physical px: a hostile scale cannot grow it past
/// 2 × 256 × 256 bytes.
pub const MAX_MASK_RADIUS: u32 = 256;

/// The anti-aliased coverage of a rounded corner, `radius` × `radius` physical px, for the
/// top-left quarter (the other three mirror it). `outer`: the corner's disc; `inner`: the same disc
/// shrunk by `stroke`, the inside edge of a border `stroke` px thick.
#[derive(Debug, PartialEq, Eq)]
pub struct CornerMask {
    pub radius: u32,
    pub stroke: u32,
    outer: Vec<u8>,
    inner: Vec<u8>,
}

impl CornerMask {
    pub fn new(radius: u32, stroke: u32) -> CornerMask {
        let n = radius as usize;
        let (mut outer, mut inner) = (vec![0u8; n * n], vec![0u8; n * n]);
        let (rf, sf) = (radius as f32, stroke as f32);
        let level = |v: f32| (v.clamp(0.0, 1.0) * 255.0).round() as u8;
        for cy in 0..n {
            for cx in 0..n {
                // The pixel's centre to the corner circle's centre (the same measure as `draw_frame`).
                let d = ((rf - cx as f32 - 0.5).powi(2) + (rf - cy as f32 - 0.5).powi(2)).sqrt();
                outer[cy * n + cx] = level(rf - d + 0.5);
                inner[cy * n + cx] = level(rf - sf - d + 0.5);
            }
        }
        CornerMask { radius, stroke, outer, inner }
    }

    /// The disc's coverage of pixel (`cx`, `cy`) of the top-left quarter; 0 outside the mask.
    pub fn outer_at(&self, cx: u32, cy: u32) -> u8 {
        self.at(&self.outer, cx, cy)
    }

    /// The shrunk disc's coverage: a border's ring is `outer_at - inner_at`.
    pub fn inner_at(&self, cx: u32, cy: u32) -> u8 {
        self.at(&self.inner, cx, cy)
    }

    /// The coverage of pixel (`cx`, `cy`) by the disc shrunk by `stroke` physical px, for a border
    /// thicker than the mask's own: `inner_at` when `stroke` is the mask's.
    pub fn shrunk_at(&self, cx: u32, cy: u32, stroke: u32) -> u8 {
        if cx >= self.radius || cy >= self.radius {
            return 0;
        }
        let (rf, sf) = (self.radius as f32, stroke as f32);
        let d = ((rf - cx as f32 - 0.5).powi(2) + (rf - cy as f32 - 0.5).powi(2)).sqrt();
        ((rf - sf - d + 0.5).clamp(0.0, 1.0) * 255.0).round() as u8
    }

    fn at(&self, v: &[u8], cx: u32, cy: u32) -> u8 {
        if cx >= self.radius || cy >= self.radius {
            return 0;
        }
        v.get(cy as usize * self.radius as usize + cx as usize).copied().unwrap_or(0)
    }
}

/// Corner masks per (logical radius, scale), each created on its first use and kept: a style
/// that never draws a rounded shape never makes one, and a repaint reuses them (a few KB each).
///
/// Bound: the cache never evicts, its callers bound it. Every radius they ask is fitted
/// (`blocks::fitted_radius`) from the island radius (at most 8) or `floating::FLOAT_RADIUS` (10),
/// so 0..=10: at most 11 masks per scale seen (one or two per session), each
/// 2 × (radius × scale)² bytes with its physical radius capped at `MAX_MASK_RADIUS`. At scale 1
/// and 2 together that is at most 22 masks and about 4 KB. A box's shapes (`Fonts::paint_boxed`)
/// ask 4, 5 and 6, and a switch two radii set by the font's advance (its track and its knob, a
/// few px): a handful more per scale.
#[derive(Debug, Default)]
pub struct MaskCache {
    masks: Vec<((u32, i32), CornerMask)>,
}

impl MaskCache {
    /// The mask for `radius` logical px at `scale` (stroke: one logical px), made on first use.
    pub fn get(&mut self, radius: u32, scale: i32) -> &CornerMask {
        let e = scale.max(1);
        let i = match self.masks.iter().position(|(key, _)| *key == (radius, e)) {
            Some(i) => i,
            None => {
                let phys = radius.saturating_mul(e as u32).min(MAX_MASK_RADIUS);
                self.masks.push(((radius, e), CornerMask::new(phys, (e as u32).min(phys))));
                self.masks.len() - 1
            }
        };
        &self.masks[i].1
    }

    /// Masks made so far.
    pub fn len(&self) -> usize {
        self.masks.len()
    }

    pub fn is_empty(&self) -> bool {
        self.masks.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The top-left quarter of an 8 px corner: transparent at the very corner, opaque inside, a
    /// partial coverage on the arc; symmetric about its diagonal.
    #[test]
    fn a_corner_mask_is_anti_aliased_on_its_arc() {
        let mut cache = MaskCache::default();
        let m = cache.get(8, 1);
        assert_eq!((m.radius, m.stroke), (8, 1));
        assert_eq!((m.outer_at(0, 0), m.outer_at(1, 1)), (0, 0), "outside the disc");
        let arc = m.outer_at(2, 2);
        assert!(arc > 0 && arc < 255, "the arc is anti-aliased: {arc}");
        assert_eq!((m.outer_at(3, 3), m.outer_at(7, 7), m.outer_at(7, 1)), (255, 255, 255));
        for y in 0..8 {
            for x in 0..8 {
                assert_eq!(m.outer_at(x, y), m.outer_at(y, x), "({x}, {y})");
                assert!(m.inner_at(x, y) <= m.outer_at(x, y), "the inner disc is inside the outer");
            }
        }
        assert_eq!(m.inner_at(2, 2), 0, "one px in: the border's ring there");
        assert_eq!(m.inner_at(4, 4), 255);
        assert_eq!(m.outer_at(8, 0), 0, "past the mask: nothing");
    }

    /// A thicker border's inner disc: the mask's own at its stroke, smaller and nested beyond.
    #[test]
    fn shrunk_at_matches_inner_at_for_the_masks_stroke_and_shrinks_with_more() {
        let mut cache = MaskCache::default();
        let m = cache.get(10, 2);
        for y in 0..m.radius {
            for x in 0..m.radius {
                assert_eq!(m.shrunk_at(x, y, m.stroke), m.inner_at(x, y), "({x}, {y})");
                assert!(m.shrunk_at(x, y, 2 * m.stroke) <= m.shrunk_at(x, y, m.stroke), "({x}, {y})");
            }
        }
        let strictly = (0..m.radius).any(|i| m.shrunk_at(i, i, 2 * m.stroke) < m.shrunk_at(i, i, m.stroke));
        assert!(strictly, "a thicker border covers more of the diagonal");
        assert_eq!(m.shrunk_at(m.radius, 0, 1), 0, "past the mask: nothing");
    }

    #[test]
    fn a_mask_at_scale_2_is_twice_as_large_with_a_two_px_stroke() {
        let mut cache = MaskCache::default();
        let m = cache.get(8, 2);
        assert_eq!((m.radius, m.stroke), (16, 2));
        assert_eq!(m.outer_at(0, 0), 0);
        assert!((0..16).any(|i| (1..255).contains(&m.outer_at(i, i))), "an anti-aliased arc");
        assert_eq!(m.outer_at(15, 15), 255);
    }

    /// Created on first use, one per (radius, scale), then reused as is: no allocation per frame.
    #[test]
    fn masks_are_cached_per_radius_and_scale() {
        let mut cache = MaskCache::default();
        assert!(cache.is_empty(), "nothing before the first use");
        let first = cache.get(8, 1).outer.as_ptr();
        assert_eq!(cache.get(8, 1).outer.as_ptr(), first, "the same mask again");
        assert_eq!(cache.len(), 1);
        cache.get(8, 2);
        cache.get(10, 1);
        assert_eq!(cache.len(), 3, "another scale, another radius: one more each");
        assert_eq!(cache.get(8, 1).outer.as_ptr(), first, "still the first one");
        cache.get(8, 0);
        assert_eq!(cache.len(), 3, "scale 0 is scale 1");
    }

    #[test]
    fn degenerate_masks_never_panic_nor_grow() {
        let mut cache = MaskCache::default();
        let m = cache.get(0, 1);
        assert_eq!((m.radius, m.outer_at(0, 0)), (0, 0));
        let huge = cache.get(10, 100_000);
        assert_eq!(huge.radius, MAX_MASK_RADIUS, "capped");
        assert_eq!(cache.get(u32::MAX, i32::MAX).radius, MAX_MASK_RADIUS);
        assert_eq!(cache.len(), 3, "one entry per (radius, scale) asked, whatever its size");
        cache.get(u32::MAX, i32::MAX);
        assert_eq!(cache.len(), 3, "asked again: reused");
    }
}
