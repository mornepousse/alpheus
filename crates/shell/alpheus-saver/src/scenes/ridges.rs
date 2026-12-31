//! `ridges` — minimalist 3D horizon wave ridges inspired by *Unknown Pleasures* / Joy Division.
//!
//! Draws stacked horizontal elevation lines back-to-front with true painter's occlusion, Gaussian
//! central mountain envelope, subtle shadow fill beneath each crest, and smooth multi-frequency
//! travelling pulses.

use super::{Scene, SceneKind};
use crate::render::canvas::Canvas;
use crate::render::palette::{Palette, mix_packed};

#[derive(Default)]
pub struct Ridges {
    w: u16,
    h: u16,
    time_s: f32,
    phase: f32,
}

impl Scene for Ridges {
    fn kind(&self) -> SceneKind {
        SceneKind::Ridges
    }

    fn resize(&mut self, w: u16, h: u16, seed: u64) {
        self.w = w.max(1);
        self.h = h.max(1);
        self.time_s = 0.0;
        self.phase = ((seed & 0xFF) as f32) * 0.05;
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

        // Framed poster span: 68% of width, centred vertically.
        let margin_x = w * 16 / 100;
        let x0 = margin_x;
        let x1 = (w - margin_x).max(x0 + 2);
        let span_x = (x1 - x0) as f32;

        let rows = (h / 8).clamp(18, 36);
        let top_y = h * 22 / 100;
        let bot_y = h * 84 / 100;
        let max_amp = ((h as f32) * 0.145).max(8.0);
        let t = self.time_s;

        // Back-to-front colour ramp: distant muted ridges → crisp bright foreground crests.
        let back_col = mix_packed(pal.fg_dim, pal.bg_deep, 42);
        let mid_col = mix_packed(pal.accent2, pal.fg_dim, 55);
        let front_col = pal.fg;
        let peak_col = pal.accent;
        let under_glow = mix_packed(pal.accent, pal.bg_deep, 20);

        for r in 0..rows {
            let depth = r as f32 / (rows - 1).max(1) as f32; // 0 = back, 1 = front
            let base_y = top_y + ((bot_y - top_y) * r) / (rows - 1).max(1);
            let row_col = if depth < 0.45 {
                mix_packed(mid_col, back_col, (depth * 220.0) as u16)
            } else {
                mix_packed(front_col, mid_col, ((depth - 0.45) * 180.0) as u16)
            };

            let rf = r as f32;
            let mut prev_y = base_y;

            for x in x0..x1 {
                let u = (x - x0) as f32 / span_x; // 0..1
                let centered = (u - 0.5) * 2.0; // -1..1
                // Crisp bell envelope so edges stay calm and peaks rise cleanly in the middle.
                let env = (-centered * centered * 4.8).exp();

                // Layered pulsar-style harmonic wave slowly drifting across rows.
                let p1 = (u * 11.0 + rf * 0.55 - t * 0.95 + self.phase).sin();
                let p2 = (u * 23.0 - rf * 0.82 + t * 0.62).sin() * 0.55;
                let p3 = (u * 41.0 + rf * 1.37 - t * 1.35).sin() * 0.25;
                let pulse = ((p1 + p2 + p3) * 0.5 + 0.55).clamp(0.0, 1.35);
                // Emphasize sharp pulsar spikes over gentle baseline ripples.
                let shaped = pulse * pulse * env;
                let y = (base_y - (shaped * max_amp) as i32).clamp(2, h - 2);

                // Painter's occlusion: erase everything behind this ridge from `y` down to `base_y + 3`.
                let erase_h = (base_y + 4 - y).max(1);
                canvas.rect(x, y, 1, erase_h, pal.bg_deep);

                // Subtle glowing under-rim on tall peaks for depth.
                if shaped > 0.45 {
                    canvas.set(x, y + 1, under_glow);
                    canvas.set(x, y + 2, under_glow);
                }

                // Connect vertical steps smoothly so steep pulsar crests never break into dots.
                let crest = if shaped > 0.62 && depth > 0.3 { peak_col } else { row_col };
                if x > x0 && (y - prev_y).abs() > 1 {
                    let lo = y.min(prev_y);
                    let hi = y.max(prev_y);
                    canvas.rect(x, lo, 1, hi - lo + 1, crest);
                } else {
                    canvas.set(x, y, crest);
                }
                prev_y = y;
            }
        }
    }
}
