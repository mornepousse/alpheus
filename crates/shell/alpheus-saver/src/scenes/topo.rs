//! `topo` — live animated Swiss-style topographic elevation contours.
//!
//! Evaluates a smooth multi-harmonic 2D heightfield over the canvas and traces crisp iso-contour
//! lines, highlighting every fourth index contour in the theme's accent with subtle Bayer-dithered
//! elevation shading between bands.

use super::{Scene, SceneKind};
use crate::render::canvas::{Canvas, sin64};
use crate::render::palette::{Palette, mix_packed};

#[derive(Default)]
pub struct Topo {
    w: u16,
    h: u16,
    /// Height samples stored per logical pixel for exact neighbour contour detection.
    field: Vec<i16>,
    time_ms: u32,
    seed_x: i32,
    seed_y: i32,
}

impl Topo {
    /// Smooth 4-octave fixed-point trigonometric elevation field (`0..=255`).
    #[inline]
    fn sample(&self, x: i32, y: i32, t: i32) -> i16 {
        let sx = x + self.seed_x;
        let sy = y + self.seed_y;
        // Combine four incommensurate wave directions for natural organic ridges & basins.
        let w1 = sin64((sx * 3 + sy * 2 + t) / 14);
        let w2 = sin64((sx * 2 - sy * 4 - t * 2 / 3) / 18);
        let w3 = sin64((sx * 5 + sy * 3 - t / 2) / 29);
        let w4 = sin64(((sx + sy) * 3 + sin64((sx - sy) / 10 + t / 4) / 3) / 16);
        // Sum is in `-508..=508`; map cleanly to `0..=255`.
        let sum = w1 * 3 + w2 * 3 + w3 * 2 + w4 * 2;
        ((sum + 1270) / 10).clamp(0, 255) as i16
    }

    fn recompute(&mut self) {
        let w = usize::from(self.w);
        let h = usize::from(self.h);
        if w == 0 || h == 0 {
            return;
        }
        let t = (self.time_ms / 130) as i32;
        for y in 0..h {
            let yi = y as i32;
            let row = y * w;
            for x in 0..w {
                let val = self.sample(x as i32, yi, t);
                if let Some(slot) = self.field.get_mut(row + x) {
                    *slot = val;
                }
            }
        }
    }
}

impl Scene for Topo {
    fn kind(&self) -> SceneKind {
        SceneKind::Topo
    }

    fn resize(&mut self, w: u16, h: u16, seed: u64) {
        self.w = w.max(1);
        self.h = h.max(1);
        self.time_ms = 0;
        self.seed_x = (seed & 0x3FF) as i32;
        self.seed_y = ((seed >> 10) & 0x3FF) as i32;
        self.field.resize(usize::from(self.w) * usize::from(self.h), 0);
        self.recompute();
    }

    fn step(&mut self, dt_ms: u32) {
        self.time_ms = self.time_ms.wrapping_add(dt_ms.min(200));
        self.recompute();
    }

    fn draw(&self, canvas: &mut Canvas, pal: &Palette) {
        let w = usize::from(self.w);
        let h = usize::from(self.h);
        if w < 2 || h < 2 {
            canvas.clear(pal.bg_deep);
            return;
        }

        // Precompute subtle elevation tint & contour colours from the active theme.
        let low_tint = mix_packed(pal.bg, pal.bg_deep, 55);
        let mid_tint = mix_packed(pal.mid, pal.bg_deep, 45);
        let high_tint = mix_packed(pal.blue, pal.bg_deep, 22);
        let minor_line = mix_packed(pal.fg_dim, pal.bg, 52);
        let mid_line = mix_packed(pal.cyan, pal.fg_dim, 45);
        let major_line = pal.accent;
        let peak_line = pal.fg;

        // Quantize elevation into 16 bands (`band = v / 16`): a pixel where the band differs from
        // its right or bottom neighbour lies directly on a crisp 1-pixel contour line!
        for y in 0..h {
            let row = y * w;
            let next_row = (y + 1).min(h - 1) * w;
            for x in 0..w {
                let v = self.field.get(row + x).copied().unwrap_or(0);
                let vr = self.field.get(row + (x + 1).min(w - 1)).copied().unwrap_or(v);
                let vd = self.field.get(next_row + x).copied().unwrap_or(v);

                let b = v / 16;
                let br = vr / 16;
                let bd = vd / 16;

                let xi = x as i32;
                let yi = y as i32;
                if b != br || b != bd {
                    let level = b.max(br).max(bd);
                    let line_col = if level >= 13 {
                        peak_line
                    } else if level % 4 == 0 {
                        major_line
                    } else if level % 2 == 0 {
                        mid_line
                    } else {
                        minor_line
                    };
                    canvas.set(xi, yi, line_col);
                } else {
                    canvas.set(xi, yi, pal.bg_deep);
                    // Subtle Bayer-dithered elevation wash for depth without clutter.
                    if v > 176 {
                        canvas.set_dither(xi, yi, high_tint, ((v - 176) / 10).min(8) as u8);
                    } else if v > 112 {
                        canvas.set_dither(xi, yi, mid_tint, ((v - 112) / 14).min(5) as u8);
                    } else if v > 64 {
                        canvas.set_dither(xi, yi, low_tint, 3);
                    }
                }
            }
        }
    }
}
