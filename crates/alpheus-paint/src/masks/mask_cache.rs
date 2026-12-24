//! The anti-aliased corner masks of rounded shapes, cached per radius and scale (a few hundred bytes each).

use crate::masks::corner_mask::CornerMask;

/// The largest corner radius a mask is made for, physical px: a hostile scale cannot grow it past
/// 2 × 256 × 256 bytes.
pub const MAX_MASK_RADIUS: u32 = 256;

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
