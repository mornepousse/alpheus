//! `lissajous` — analog phosphor CRT harmonic oscilloscope.
//!
//! Renders a faint calibration reticle and a continuously morphing 3D-projected Lissajous knot
//! into a decaying phosphor afterglow buffer (`fg` electron beam head → `accent` → `cyan` → dark).

use super::{Scene, SceneKind};
use crate::render::canvas::Canvas;
use crate::render::palette::{Palette, mix_packed};

#[derive(Default)]
pub struct Lissajous {
    w: u16,
    h: u16,
    /// Persistent phosphor brightness (`0..=255`).
    phosphor: Vec<u8>,
    time_s: f32,
    phase_seed: f32,
    fade_acc_ms: u32,
}

impl Lissajous {
    fn plot_glow(&mut self, x: i32, y: i32, intensity: u8) {
        let w = i32::from(self.w);
        let h = i32::from(self.h);
        let wu = usize::from(self.w);
        let set_max = |buf: &mut Vec<u8>, px: i32, py: i32, val: u8| {
            if px >= 0
                && py >= 0
                && px < w
                && py < h
                && let Some(slot) = buf.get_mut((py as usize) * wu + (px as usize))
            {
                *slot = (*slot).max(val);
            }
        };
        set_max(&mut self.phosphor, x, y, intensity);
        let halo = intensity / 2;
        set_max(&mut self.phosphor, x - 1, y, halo);
        set_max(&mut self.phosphor, x + 1, y, halo);
        set_max(&mut self.phosphor, x, y - 1, halo);
        set_max(&mut self.phosphor, x, y + 1, halo);
    }

    fn trace_beam(&mut self, t: f32) {
        let w = f32::from(self.w);
        let h = f32::from(self.h);
        if w < 8.0 || h < 8.0 {
            return;
        }
        let cx = w * 0.5;
        let cy = h * 0.5;
        let rx = w * 0.34;
        let ry = h * 0.36;

        // Smoothly morph harmonic frequency ratios so the knot continuously unfolds.
        let fx = 3.0 + (t * 0.09).sin() * 1.0;
        let fy = 2.0 + (t * 0.07).cos() * 1.0;
        let fz = 4.0 + (t * 0.05).sin() * 1.0;
        let rot = t * 0.35 + self.phase_seed;
        let (sin_r, cos_r) = rot.sin_cos();

        // Draw a crisp continuous ribbon of 320 samples along the active harmonic curve.
        let samples = 340;
        for i in 0..samples {
            let u = t * 1.85 - (i as f32) * 0.013;
            let x3 = (u * fx + self.phase_seed).sin();
            let y3 = (u * fy).sin();
            let z3 = (u * fz).cos();

            // Gentle 3D Y-axis rotation + subtle perspective depth scaling.
            let xr = x3 * cos_r - z3 * sin_r;
            let zr = x3 * sin_r + z3 * cos_r;
            let persp = 1.0 / (2.8 - zr * 0.45);
            let px = (cx + xr * rx * persp * 2.2) as i32;
            let py = (cy + y3 * ry * persp * 2.2) as i32;

            // Head of the electron beam burns brightest; tail fades smoothly into phosphor glow.
            let fade = 1.0 - (i as f32 / samples as f32);
            let val = (48.0 + fade * fade * 207.0) as u8;
            self.plot_glow(px, py, val);
        }
    }
}

impl Scene for Lissajous {
    fn kind(&self) -> SceneKind {
        SceneKind::Lissajous
    }

    fn resize(&mut self, w: u16, h: u16, seed: u64) {
        self.w = w.max(1);
        self.h = h.max(1);
        self.time_s = 0.0;
        self.fade_acc_ms = 0;
        self.phase_seed = ((seed & 0xFF) as f32) * 0.025;
        self.phosphor = vec![0; usize::from(self.w) * usize::from(self.h)];
        self.trace_beam(0.0);
    }

    fn step(&mut self, dt_ms: u32) {
        let dt = dt_ms.min(120);
        self.time_s += (dt as f32) * 0.001;
        self.fade_acc_ms = self.fade_acc_ms.saturating_add(dt);

        // Phosphor persistence decay.
        while self.fade_acc_ms >= 28 {
            self.fade_acc_ms -= 28;
            for v in &mut self.phosphor {
                *v = v.saturating_sub((*v / 7).max(4));
            }
        }
        self.trace_beam(self.time_s);
    }

    fn draw(&self, canvas: &mut Canvas, pal: &Palette) {
        let w = i32::from(self.w);
        let h = i32::from(self.h);
        canvas.clear(pal.bg_deep);

        // 1. Ultra-subtle analog oscilloscope calibration reticle.
        let grid_col = mix_packed(pal.mid, pal.bg_deep, 35);
        let tick_col = mix_packed(pal.raised, pal.bg_deep, 55);
        let cx = w / 2;
        let cy = h / 2;
        let step = (w.min(h) / 8).max(16);
        for x in (cx % step..w).step_by(step as usize) {
            for y in (0..h).step_by(4) {
                canvas.set(x, y, grid_col);
            }
        }
        for y in (cy % step..h).step_by(step as usize) {
            for x in (0..w).step_by(4) {
                canvas.set(x, y, grid_col);
            }
        }
        // Central calibrated axis hairlines with micro-ticks.
        canvas.rect(0, cy, w, 1, grid_col);
        canvas.rect(cx, 0, 1, h, grid_col);
        for dx in (0..w / 2).step_by((step / 4).max(4) as usize) {
            canvas.rect(cx + dx, cy - 1, 1, 3, tick_col);
            canvas.rect(cx - dx, cy - 1, 1, 3, tick_col);
        }
        for dy in (0..h / 2).step_by((step / 4).max(4) as usize) {
            canvas.rect(cx - 1, cy + dy, 3, 1, tick_col);
            canvas.rect(cx - 1, cy - dy, 3, 1, tick_col);
        }

        // 2. Phosphor afterglow mapped through a glowing theme ramp.
        let ramp = [
            pal.bg_deep,
            mix_packed(pal.cyan, pal.bg_deep, 22),
            mix_packed(pal.cyan, pal.bg_deep, 46),
            mix_packed(pal.accent, pal.cyan, 50),
            pal.accent,
            mix_packed(pal.fg, pal.accent, 35),
            mix_packed(pal.fg, pal.accent, 72),
            pal.fg,
        ];
        let wu = usize::from(self.w);
        for y in 0..usize::from(self.h) {
            let row = y * wu;
            let yi = y as i32;
            for x in 0..wu {
                let v = self.phosphor.get(row + x).copied().unwrap_or(0);
                if v >= 12 {
                    let level = (usize::from(v) * 7 / 255).min(7);
                    canvas.set(x as i32, yi, ramp[level]);
                }
            }
        }
    }
}
