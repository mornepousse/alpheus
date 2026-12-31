//! `silk` — domain-warped liquid silk / ink shader inspired by macOS Sequoia & Inigo Quilez.
//!
//! Evaluates nested trigonometric domain warping (`f(p + f(p + f(p)))`) on a lightweight 2×2
//! coarse field and renders smooth luminous folds with Bayer 4×4 ordered dithering in the active
//! alpheus theme palette.

use super::{Scene, SceneKind};
use crate::render::canvas::{Canvas, bayer_hit};
use crate::render::palette::{Palette, mix_packed};

const COARSE: usize = 2;

#[derive(Default)]
pub struct Silk {
    w: u16,
    h: u16,
    gw: usize,
    gh: usize,
    time_s: f32,
    seed: f32,
    /// Coarse folded luminance (`0..=255`).
    luma: Vec<u8>,
    /// Coarse colour-shift warp magnitude (`0..=255`).
    tint: Vec<u8>,
}

impl Silk {
    /// Smooth 3-octave trigonometric field in roughly `[-1.0, 1.0]`.
    #[inline]
    fn fbm(x: f32, y: f32, t: f32) -> f32 {
        let a = (x * 1.15 + t * 0.22).sin() * (y * 1.05 - t * 0.17).cos();
        let b = ((x * 2.1 - y * 1.7 + t * 0.14).sin() + (x * 1.3 + y * 2.3 - t * 0.19).cos()) * 0.28;
        let c = (x * 3.7 + y * 3.1 + t * 0.27).sin() * 0.14;
        a * 0.58 + b + c
    }

    fn compute_field(&mut self) {
        let (gw, gh) = (self.gw, self.gh);
        if gw == 0 || gh == 0 {
            return;
        }
        let t = self.time_s + self.seed;
        let inv_min = 1.0 / (gw.min(gh) as f32).max(16.0);
        let cx = (gw as f32) * 0.5;
        let cy = (gh as f32) * 0.5;

        for y in 0..gh {
            let py = ((y as f32) - cy) * inv_min * 3.1;
            let row = y * gw;
            for x in 0..gw {
                let px = ((x as f32) - cx) * inv_min * 3.1;

                // First domain warp `q`.
                let qx = Self::fbm(px, py, t);
                let qy = Self::fbm(px + 2.6, py + 1.4, t * 0.92 + 1.1);

                // Second nested domain warp `r` creates silky marble folds.
                let rx = Self::fbm(px + 1.45 * qx + 1.7, py + 1.45 * qy + 2.9, t * 0.85 + 2.3);
                let ry = Self::fbm(px + 1.45 * qx + 4.1, py + 1.45 * qy + 0.8, t * 0.78 + 3.7);

                let f = Self::fbm(px + 1.35 * rx, py + 1.35 * ry, t * 0.7);
                // Smooth silky ridge intensity + gentle edge vignette.
                let edge_r2 = ((px * 0.22).powi(2) + (py * 0.22).powi(2)).min(1.0);
                let vignette = (1.0 - edge_r2 * 0.45).clamp(0.45, 1.0);
                let ridge = (1.0 - (f * 1.15).abs().clamp(0.0, 1.0)).powi(2);
                let base = (f * 0.5 + 0.5).clamp(0.0, 1.0);
                let lum = ((base * 0.58 + ridge * 0.48) * vignette).clamp(0.0, 1.0);

                let shift = ((qx * qx + qy * qy).sqrt() * 0.65 + (rx * 0.5 + 0.5) * 0.35).clamp(0.0, 1.0);

                let idx = row + x;
                if let Some(ls) = self.luma.get_mut(idx) {
                    *ls = (lum * 255.0) as u8;
                }
                if let Some(ts) = self.tint.get_mut(idx) {
                    *ts = (shift * 255.0) as u8;
                }
            }
        }
    }
}

impl Scene for Silk {
    fn kind(&self) -> SceneKind {
        SceneKind::Silk
    }

    fn resize(&mut self, w: u16, h: u16, seed: u64) {
        self.w = w.max(1);
        self.h = h.max(1);
        self.gw = (usize::from(self.w) / COARSE).clamp(1, 320);
        self.gh = (usize::from(self.h) / COARSE).clamp(1, 180);
        let len = self.gw * self.gh;
        self.luma = vec![0; len];
        self.tint = vec![0; len];
        self.time_s = 0.0;
        self.seed = ((seed & 0xFF) as f32) * 0.05;
        self.compute_field();
    }

    fn step(&mut self, dt_ms: u32) {
        self.time_s += (dt_ms.min(120) as f32) * 0.001;
        self.compute_field();
    }

    fn draw(&self, canvas: &mut Canvas, pal: &Palette) {
        let cw = usize::from(canvas.width());
        let ch = usize::from(canvas.height());
        if self.gw == 0 || self.gh == 0 {
            canvas.clear(pal.bg_deep);
            return;
        }

        // Two harmonized silk palettes blended dynamically by the warp field `tint`.
        let cool_ramp = [pal.bg_deep, mix_packed(pal.blue, pal.bg_deep, 32), mix_packed(pal.accent, pal.bg, 72), pal.cyan, pal.fg];
        let warm_ramp = [pal.bg_deep, mix_packed(pal.purple, pal.bg_deep, 35), pal.accent2, mix_packed(pal.orange, pal.accent, 55), pal.fg];
        let segs = cool_ramp.len() - 1;

        for y in 0..ch {
            let sy = (y * self.gh / ch.max(1)).min(self.gh - 1);
            let row = sy * self.gw;
            let yi = y as i32;
            for x in 0..cw {
                let sx = (x * self.gw / cw.max(1)).min(self.gw - 1);
                let idx = row + sx;
                let lv = self.luma.get(idx).copied().unwrap_or(0);
                let tv = self.tint.get(idx).copied().unwrap_or(0);
                let xi = x as i32;

                // Choose between cool and warm silk ramps via Bayer dithering on `tv`.
                let ramp_mix = (usize::from(tv) * 16 / 255) as u8;
                let ramp = if bayer_hit(xi.wrapping_add(1), yi, ramp_mix) { &warm_ramp } else { &cool_ramp };

                let scaled = usize::from(lv) * segs * 16 / 255;
                let ri = (scaled / 16).min(segs - 1);
                let frac = (scaled - ri * 16).min(16) as u8;
                let col = if bayer_hit(xi, yi, frac) { ramp[ri + 1] } else { ramp[ri] };
                canvas.set(xi, yi, col);
            }
        }
    }
}
