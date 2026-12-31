//! `pendulum` — kinetic Pendulum Wave harmonograph with synchronized phase helices.
//!
//! Twenty luminous spheres oscillate at harmonically spaced frequencies (`16 + i` cycles per 60s),
//! morphing smoothly from a single travelling wave into double helices, triple spirals, and
//! alternating phase rows before realigning cleanly every minute.

use std::f32::consts::TAU;

use super::{Scene, SceneKind};
use crate::render::canvas::Canvas;
use crate::render::palette::{Palette, mix_packed};

const COUNT: usize = 20;
const CYCLE_S: f32 = 60.0;
const BASE_CYCLES: f32 = 16.0;

#[derive(Default)]
pub struct Pendulum {
    w: u16,
    h: u16,
    time_s: f32,
}

impl Pendulum {
    /// Returns `(screen_x, screen_y, depth -1..1)` for pendulum index `i` at time `t`.
    fn position(&self, i: usize, t: f32) -> (f32, f32, f32) {
        let wf = f32::from(self.w);
        let hf = f32::from(self.h);
        let margin_x = wf * 0.10;
        let span_x = (wf - margin_x * 2.0).max(1.0);
        let frac = (i as f32) / ((COUNT - 1) as f32);
        let x = margin_x + frac * span_x;

        let freq = (BASE_CYCLES + (i as f32)) / CYCLE_S;
        let angle = t * freq * TAU;
        let swing = angle.sin();
        let depth = angle.cos();

        let cy = hf * 0.52;
        let amp_y = hf * 0.30;
        let y = cy + swing * amp_y;
        (x, y, depth)
    }
}

impl Scene for Pendulum {
    fn kind(&self) -> SceneKind {
        SceneKind::Pendulum
    }

    fn resize(&mut self, w: u16, h: u16, seed: u64) {
        self.w = w.max(1);
        self.h = h.max(1);
        // Start slightly into the first wave formation so frame 0 is already dynamic.
        self.time_s = 3.5 + ((seed & 0x1F) as f32) * 0.25;
    }

    fn step(&mut self, dt_ms: u32) {
        self.time_s = (self.time_s + (dt_ms.min(120) as f32) * 0.001) % CYCLE_S;
    }

    fn draw(&self, canvas: &mut Canvas, pal: &Palette) {
        let w = i32::from(canvas.width());
        let h = i32::from(canvas.height());
        canvas.clear(pal.bg_deep);
        if w < 32 || h < 24 {
            return;
        }

        let top_bar_y = (h * 11) / 100;
        let margin_x = (w * 10) / 100;
        let bar_col = mix_packed(pal.mid, pal.bg_deep, 75);
        let string_col = mix_packed(pal.mid, pal.bg_deep, 42);
        let link_col = mix_packed(pal.accent, pal.bg_deep, 35);
        let trail_col = mix_packed(pal.accent2, pal.bg_deep, 48);

        // Minimalist overhead suspension rail.
        canvas.rect(margin_x.saturating_sub(4), top_bar_y, (w - margin_x * 2 + 8).max(1), 1, bar_col);

        // Precompute current positions of all 20 spheres.
        let mut pts = [(0.0_f32, 0.0_f32, 0.0_f32); COUNT];
        for (i, slot) in pts.iter_mut().enumerate() {
            *slot = self.position(i, self.time_s);
        }

        // Draw subtle echo ghost trails behind each sphere for fluid motion readability.
        for step_back in (1..=5).rev() {
            let past_t = (self.time_s - (step_back as f32) * 0.045).rem_euclid(CYCLE_S);
            let fade_pct = (60 - step_back * 10).max(10) as u16;
            let col = mix_packed(trail_col, pal.bg_deep, fade_pct);
            for i in 0..COUNT {
                let (px, py, _) = self.position(i, past_t);
                canvas.set(px.round() as i32, py.round() as i32, col);
            }
        }

        // Draw delicate suspension threads and harmonic connecting filament.
        for (i, &(x, y, _)) in pts.iter().enumerate() {
            let xi = x.round() as i32;
            let yi = y.round() as i32;
            canvas.line(xi, top_bar_y + 1, xi, yi, string_col);
            canvas.set(xi, top_bar_y, pal.fg_dim);
            if i + 1 < COUNT {
                let (nx, ny, _) = pts[i + 1];
                canvas.line(xi, yi, nx.round() as i32, ny.round() as i32, link_col);
            }
        }

        // Draw spheres sorted back-to-front by `depth` so foreground orbs pop cleanly.
        let mut order: [usize; COUNT] = core::array::from_fn(|i| i);
        order.sort_by(|&a, &b| pts[a].2.total_cmp(&pts[b].2));

        let base_r = (w.min(h) / 56).clamp(2, 6);
        for i in order {
            let (x, y, depth) = pts[i];
            let xi = x.round() as i32;
            let yi = y.round() as i32;
            let r = (base_r + if depth > 0.35 { 1 } else { 0 }).max(2);

            let pct = ((i * 100) / (COUNT - 1)) as u16;
            let hue =
                if pct < 50 { mix_packed(pal.accent, pal.accent2, pct * 2) } else { mix_packed(pal.cyan, pal.accent, (pct - 50) * 2) };
            let shaded = if depth < 0.0 { mix_packed(hue, pal.bg_deep, (72.0 + depth * 28.0) as u16) } else { hue };

            // Subtle ambient glow + solid sphere + specular pinpoint.
            canvas.dither_glow(xi, yi, r * 2 + 2, shaded, if depth > 0.0 { 7 } else { 4 });
            canvas.circle(xi, yi, r, shaded);
            if r >= 2 {
                canvas.set(xi - r / 2, yi - r / 2, pal.fg);
            }
        }
    }
}
