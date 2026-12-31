//! `halftone` — Nothing OS / Teenage Engineering kinetic dot-matrix wave field.
//!
//! Renders a clean precision grid of circular dots whose radius and luminance pulse smoothly
//! across interfering radial and linear waves, creating a sleek industrial design display.

use super::{Scene, SceneKind};
use crate::render::canvas::Canvas;
use crate::render::palette::{Palette, mix_packed};

#[derive(Default)]
pub struct Halftone {
    w: u16,
    h: u16,
    time_s: f32,
    seed: f32,
}

impl Scene for Halftone {
    fn kind(&self) -> SceneKind {
        SceneKind::Halftone
    }

    fn resize(&mut self, w: u16, h: u16, seed: u64) {
        self.w = w.max(1);
        self.h = h.max(1);
        self.time_s = 0.0;
        self.seed = ((seed & 0xFF) as f32) * 0.05;
    }

    fn step(&mut self, dt_ms: u32) {
        self.time_s += (dt_ms.min(200) as f32) * 0.001;
    }

    fn draw(&self, canvas: &mut Canvas, pal: &Palette) {
        let w = i32::from(self.w);
        let h = i32::from(self.h);
        canvas.clear(pal.bg_deep);
        if w < 16 || h < 16 {
            return;
        }

        // Precision dot-matrix pitch adapted cleanly to logical canvas resolution.
        let pitch = (w.min(h) / 36).clamp(6, 12);
        let max_r = (pitch / 2 - 1).max(1);
        let cols = (w / pitch).max(1);
        let rows = (h / pitch).max(1);
        let ox = (w - cols * pitch) / 2 + pitch / 2;
        let oy = (h - rows * pitch) / 2 + pitch / 2;

        let t = self.time_s + self.seed;
        // Two gently orbiting wave emitters for hypnotic interference ripples.
        let e1x = cols as f32 * (0.35 + 0.22 * (t * 0.34).sin());
        let e1y = rows as f32 * (0.45 + 0.25 * (t * 0.26).cos());
        let e2x = cols as f32 * (0.68 + 0.20 * (t * 0.29 + 2.1).cos());
        let e2y = rows as f32 * (0.55 + 0.24 * (t * 0.37 + 1.0).sin());

        let dim_dot = mix_packed(pal.mid, pal.bg_deep, 60);
        let mid_dot = mix_packed(pal.fg_dim, pal.mid, 65);
        let hi_primary = pal.accent;
        let hi_secondary = pal.cyan;
        let peak_dot = pal.fg;

        for ry in 0..rows {
            let cy = oy + ry * pitch;
            let ryf = ry as f32;
            for rx in 0..cols {
                let cx = ox + rx * pitch;
                let rxf = rx as f32;

                let d1 = ((rxf - e1x).powi(2) + (ryf - e1y).powi(2)).sqrt();
                let d2 = ((rxf - e2x).powi(2) + (ryf - e2y).powi(2)).sqrt();

                let w1 = (d1 * 0.42 - t * 2.1).sin();
                let w2 = (d2 * 0.36 - t * 1.65).sin();
                let sweep = ((rxf * 0.14 + ryf * 0.08) - t * 0.9).sin() * 0.45;
                let energy = ((w1 + w2 + sweep) * 0.38 + 0.5).clamp(0.0, 1.0);

                if energy < 0.16 {
                    // Subtle resting pin-dot so the precision grid stays visible.
                    canvas.set(cx, cy, dim_dot);
                } else {
                    let r = ((energy * (max_r as f32 + 0.45)) as i32).clamp(1, max_r);
                    let col = if energy > 0.86 {
                        peak_dot
                    } else if energy > 0.62 {
                        if w1 >= w2 { hi_primary } else { hi_secondary }
                    } else if energy > 0.38 {
                        mid_dot
                    } else {
                        dim_dot
                    };
                    canvas.circle(cx, cy, r, col);
                    if energy > 0.78 && r >= 2 {
                        canvas.set(cx - r / 2, cy - r / 2, pal.fg);
                    }
                }
            }
        }
    }
}
