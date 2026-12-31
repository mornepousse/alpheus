//! `turing` — organic Gray-Scott reaction-diffusion patterns (coral, mitosis & labyrinth stripes).
//!
//! Runs the classic Gray-Scott PDE on a compact 2×2-pixel simulation grid so it evolves smoothly
//! at 30 FPS on CPU, drifting gently across parameter regimes and rendered through a crisp
//! Bayer-dithered theme palette.

use super::{Rng, Scene, SceneKind};
use crate::render::canvas::{Canvas, bayer_hit};
use crate::render::palette::{Palette, mix_packed};

/// Logical pixels per simulation cell (2×2 gives silky speed and crisp organic pixel texture).
const CELL: usize = 2;

#[derive(Default)]
pub struct Turing {
    sw: usize,
    sh: usize,
    u: Vec<f32>,
    v: Vec<f32>,
    u_next: Vec<f32>,
    v_next: Vec<f32>,
    time_s: f32,
    rng: Option<Rng>,
    step_acc_ms: u32,
}

impl Turing {
    fn rng_mut(&mut self) -> &mut Rng {
        self.rng.get_or_insert_with(|| Rng::new(71))
    }

    fn seed_spots(&mut self, count: usize) {
        let (w, h) = (self.sw, self.sh);
        if w < 6 || h < 6 {
            return;
        }
        for _ in 0..count {
            let cx = 3 + self.rng_mut().range((w - 6) as u32) as usize;
            let cy = 3 + self.rng_mut().range((h - 6) as u32) as usize;
            let r = 2 + self.rng_mut().range(3) as usize;
            let y0 = cy.saturating_sub(r);
            let y1 = (cy + r).min(h - 1);
            let x0 = cx.saturating_sub(r);
            let x1 = (cx + r).min(w - 1);
            for y in y0..=y1 {
                for x in x0..=x1 {
                    let idx = y * w + x;
                    let v_init = 0.25 + (self.rng_mut().range(100) as f32) * 0.001;
                    if let Some(us) = self.u.get_mut(idx) {
                        *us = 0.50;
                    }
                    if let Some(vs) = self.v.get_mut(idx) {
                        *vs = v_init;
                    }
                }
            }
        }
    }

    fn step_pde(&mut self) {
        let (w, h) = (self.sw, self.sh);
        if w < 3 || h < 3 {
            return;
        }
        // Slowly breathe between coral labyrinth (`f=0.037, k=0.060`) and mitosis (`f=0.030, k=0.058`).
        let morph = (self.time_s * 0.08).sin() * 0.5 + 0.5;
        let feed = 0.031 + morph * 0.009;
        let kill = 0.0575 + morph * 0.0035;
        let du = 0.21_f32;
        let dv = 0.105_f32;

        let mut active_cells = 0usize;
        for y in 0..h {
            let ym = if y == 0 { h - 1 } else { y - 1 };
            let yp = if y + 1 == h { 0 } else { y + 1 };
            let row = y * w;
            let row_m = ym * w;
            let row_p = yp * w;
            for x in 0..w {
                let xm = if x == 0 { w - 1 } else { x - 1 };
                let xp = if x + 1 == w { 0 } else { x + 1 };
                let idx = row + x;

                let uc = self.u[idx];
                let vc = self.v[idx];

                // 9-point isotropic Laplacian stencil.
                let lap_u = (self.u[row + xm] + self.u[row + xp] + self.u[row_m + x] + self.u[row_p + x]) * 0.2
                    + (self.u[row_m + xm] + self.u[row_m + xp] + self.u[row_p + xm] + self.u[row_p + xp]) * 0.05
                    - uc;
                let lap_v = (self.v[row + xm] + self.v[row + xp] + self.v[row_m + x] + self.v[row_p + x]) * 0.2
                    + (self.v[row_m + xm] + self.v[row_m + xp] + self.v[row_p + xm] + self.v[row_p + xp]) * 0.05
                    - vc;

                let uvv = uc * vc * vc;
                let nu = (uc + (du * lap_u - uvv + feed * (1.0 - uc))).clamp(0.0, 1.0);
                let nv = (vc + (dv * lap_v + uvv - (feed + kill) * vc)).clamp(0.0, 1.0);
                if nv > 0.12 {
                    active_cells += 1;
                }
                self.u_next[idx] = nu;
                self.v_next[idx] = nv;
            }
        }
        std::mem::swap(&mut self.u, &mut self.u_next);
        std::mem::swap(&mut self.v, &mut self.v_next);

        if active_cells < (w * h) / 400 {
            self.seed_spots(8);
        }
    }
}

impl Scene for Turing {
    fn kind(&self) -> SceneKind {
        SceneKind::Turing
    }

    fn resize(&mut self, w: u16, h: u16, seed: u64) {
        self.sw = (usize::from(w.max(1)) / CELL).clamp(1, 240);
        self.sh = (usize::from(h.max(1)) / CELL).clamp(1, 140);
        self.time_s = 0.0;
        self.step_acc_ms = 0;
        let len = self.sw * self.sh;
        self.u = vec![1.0; len];
        self.v = vec![0.0; len];
        self.u_next = vec![1.0; len];
        self.v_next = vec![0.0; len];
        self.rng = Some(Rng::new(seed ^ 0x70A1_0007));

        let spots = (len / 900).clamp(6, 22);
        self.seed_spots(spots);
        // Pre-evolve so the opening frame already shows crisp Turing coral rings.
        for _ in 0..90 {
            self.step_pde();
        }
    }

    fn step(&mut self, dt_ms: u32) {
        let dt = dt_ms.min(120);
        self.time_s += (dt as f32) * 0.001;
        self.step_acc_ms = self.step_acc_ms.saturating_add(dt);
        // Run 4 PDE iterations per 33 ms frame for fluid organic growth.
        while self.step_acc_ms >= 33 {
            self.step_acc_ms -= 33;
            for _ in 0..4 {
                self.step_pde();
            }
        }
    }

    fn draw(&self, canvas: &mut Canvas, pal: &Palette) {
        let cw = usize::from(canvas.width());
        let ch = usize::from(canvas.height());
        if self.sw == 0 || self.sh == 0 {
            canvas.clear(pal.bg_deep);
            return;
        }

        // Sleek 5-stop organic ramp: obsidian → subtle slate → accent2 → cyan → crisp fg crest.
        let ramp = [pal.bg_deep, mix_packed(pal.mid, pal.bg_deep, 55), mix_packed(pal.accent2, pal.mid, 65), pal.accent, pal.fg];
        let segs = ramp.len() - 1;

        for y in 0..ch {
            let sy = (y * self.sh / ch.max(1)).min(self.sh - 1);
            let row = sy * self.sw;
            let yi = y as i32;
            for x in 0..cw {
                let sx = (x * self.sw / cw.max(1)).min(self.sw - 1);
                let v = self.v.get(row + sx).copied().unwrap_or(0.0);
                // Stretch chemical `v` (typical active range 0.04..0.38) across the colour ramp.
                let norm = ((v - 0.04) / 0.32).clamp(0.0, 1.0);
                let scaled = (norm * (segs as f32) * 16.0) as usize;
                let idx = (scaled / 16).min(segs - 1);
                let frac = (scaled - idx * 16).min(16) as u8;
                let col = if bayer_hit(x as i32, yi, frac) { ramp[idx + 1] } else { ramp[idx] };
                canvas.set(x as i32, yi, col);
            }
        }
    }
}
