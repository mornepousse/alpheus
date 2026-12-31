//! `chladni` — acoustic Chladni sand-plate resonance figures.
//!
//! Simulates over a thousand fine luminous sand grains vibrating across a resonant square plate
//! governed by `cos(n*pi*u)*cos(m*pi*v) - cos(m*pi*u)*cos(n*pi*v) = 0`. Grains settle along nodal
//! mandalas, then scatter and reform whenever the acoustic harmonic `(n, m)` transitions.

use std::f32::consts::PI;

use super::{Rng, Scene, SceneKind};
use crate::render::canvas::{Canvas, bayer_hit};
use crate::render::palette::{Palette, mix_packed};

const PARTICLES: usize = 1600;
const MODE_HOLD_S: f32 = 8.0;

/// Curated symmetric acoustic mode pairs `(n, m)` that form striking geometric mandalas.
const MODES: [(f32, f32); 9] = [(1.0, 3.0), (2.0, 3.0), (1.0, 4.0), (2.0, 5.0), (3.0, 4.0), (3.0, 5.0), (2.0, 6.0), (4.0, 5.0), (3.0, 7.0)];

struct Grain {
    /// Normalized plate coordinates in `[-1.0, 1.0]`.
    u: f32,
    v: f32,
    /// Visual settle factor (`0.0` = scattered/vibrating, `1.0` = resting on a nodal line).
    settled: f32,
}

#[derive(Default)]
pub struct Chladni {
    w: u16,
    h: u16,
    rng: Option<Rng>,
    grains: Vec<Grain>,
    /// Persistent phosphor-like trail intensity buffer (`0..=255`) at canvas resolution.
    trail: Vec<u8>,
    mode_idx: usize,
    mode_timer: f32,
    cur_n: f32,
    cur_m: f32,
    burst_s: f32,
}

impl Chladni {
    #[inline]
    fn field(u: f32, v: f32, n: f32, m: f32) -> f32 {
        let pu = u * PI;
        let pv = v * PI;
        (n * pu).cos() * (m * pv).cos() - (m * pu).cos() * (n * pv).cos()
    }

    fn plate_bounds(&self) -> (i32, i32, i32) {
        let w = i32::from(self.w);
        let h = i32::from(self.h);
        let side = (w.min(h) * 84 / 100).max(8);
        let ox = (w - side) / 2;
        let oy = (h - side) / 2;
        (ox, oy, side)
    }

    fn deposit_grains(&mut self) {
        let w = usize::from(self.w);
        let h = usize::from(self.h);
        if w == 0 || h == 0 {
            return;
        }
        let (ox, oy, side) = self.plate_bounds();
        let half = (side as f32) * 0.5;
        let cx = (ox as f32) + half;
        let cy = (oy as f32) + half;

        for g in &self.grains {
            let px = (cx + g.u * (half - 2.0)).round() as i32;
            let py = (cy + g.v * (half - 2.0)).round() as i32;
            if px >= 0 && py >= 0 {
                let ux = px as usize;
                let uy = py as usize;
                if ux < w && uy < h {
                    let boost = if g.settled > 0.7 { 145u8 } else { 85u8 };
                    let idx = uy * w + ux;
                    if let Some(cell) = self.trail.get_mut(idx) {
                        *cell = cell.saturating_add(boost);
                    }
                    // Subtle soft halo on settled nodal grains.
                    if g.settled > 0.75 {
                        for &(dx, dy) in &[(1i32, 0), (-1, 0), (0, 1), (0, -1)] {
                            let nx = px + dx;
                            let ny = py + dy;
                            if nx >= 0 && ny >= 0 {
                                let nux = nx as usize;
                                let nuy = ny as usize;
                                if nux < w
                                    && nuy < h
                                    && let Some(nc) = self.trail.get_mut(nuy * w + nux)
                                {
                                    *nc = (*nc).max(58);
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}

impl Scene for Chladni {
    fn kind(&self) -> SceneKind {
        SceneKind::Chladni
    }

    fn resize(&mut self, w: u16, h: u16, seed: u64) {
        self.w = w.max(1);
        self.h = h.max(1);
        let mut rng = Rng::new(seed ^ 0xC41A_D101);
        self.trail = vec![0; usize::from(self.w) * usize::from(self.h)];
        self.mode_idx = (rng.next_u32() as usize) % MODES.len();
        let (n, m) = MODES[self.mode_idx];
        self.cur_n = n;
        self.cur_m = m;
        self.mode_timer = 0.0;
        self.burst_s = 0.4;

        self.grains.clear();
        self.grains.reserve(PARTICLES);
        for _ in 0..PARTICLES {
            let u = (rng.range(2000) as f32) * 0.001 - 1.0;
            let v = (rng.range(2000) as f32) * 0.001 - 1.0;
            self.grains.push(Grain { u, v, settled: 0.0 });
        }
        self.rng = Some(rng);
        // Warm up briefly so the first frame already reveals emerging geometry.
        for _ in 0..18 {
            self.step(33);
        }
    }

    fn step(&mut self, dt_ms: u32) {
        let dt = (dt_ms.min(80) as f32) * 0.001;
        let Some(mut rng) = self.rng else {
            return;
        };

        // Fade trail gently for silky motion traces during transitions.
        let decay = ((dt * 260.0) as u8).clamp(3, 24);
        for px in &mut self.trail {
            *px = px.saturating_sub(decay);
        }

        self.mode_timer += dt;
        if self.mode_timer >= MODE_HOLD_S {
            self.mode_timer = 0.0;
            self.mode_idx = (self.mode_idx + 1) % MODES.len();
            self.burst_s = 0.55;
        }
        self.burst_s = (self.burst_s - dt).max(0.0);

        let (target_n, target_m) = MODES[self.mode_idx];
        let blend = (dt * 2.4).min(1.0);
        self.cur_n += (target_n - self.cur_n) * blend;
        self.cur_m += (target_m - self.cur_m) * blend;

        let n = self.cur_n;
        let m = self.cur_m;
        let eps = 0.008_f32;
        let jitter_boost = 1.0 + self.burst_s * 2.6;

        for g in &mut self.grains {
            let val = Self::field(g.u, g.v, n, m);
            let amp = val.abs().min(2.0);

            // Gradient push toward the nearest nodal line (`|C| -> 0`) + acoustic vibration.
            let du = (Self::field(g.u + eps, g.v, n, m) - val) / eps;
            let dv = (Self::field(g.u, g.v + eps, n, m) - val) / eps;
            let sign = if val >= 0.0 { 1.0 } else { -1.0 };
            let grad_len = (du * du + dv * dv).sqrt().max(0.25);
            let pull = (amp * 0.42 * dt).min(0.06);

            let rx = ((rng.range(2001) as f32) * 0.001 - 1.0) * (amp * 0.24 + 0.006) * jitter_boost * dt;
            let ry = ((rng.range(2001) as f32) * 0.001 - 1.0) * (amp * 0.24 + 0.006) * jitter_boost * dt;

            g.u -= (sign * du / grad_len) * pull;
            g.v -= (sign * dv / grad_len) * pull;
            g.u += rx;
            g.v += ry;

            // Bounce softly inside the resonant plate; respawn outliers occasionally.
            if !(-0.98..=0.98).contains(&g.u) || !(-0.98..=0.98).contains(&g.v) {
                g.u = (rng.range(1920) as f32) * 0.001 - 0.96;
                g.v = (rng.range(1920) as f32) * 0.001 - 0.96;
                g.settled = 0.0;
            } else {
                let target_settled = (1.0 - amp * 2.2).clamp(0.0, 1.0);
                g.settled += (target_settled - g.settled) * (dt * 6.0).min(1.0);
            }
        }

        self.rng = Some(rng);
        self.deposit_grains();
    }

    fn draw(&self, canvas: &mut Canvas, pal: &Palette) {
        let w = usize::from(canvas.width());
        let h = usize::from(canvas.height());
        canvas.clear(pal.bg_deep);
        if w < 8 || h < 8 {
            return;
        }

        // Subtle resonant plate frame & faint nodal background sheen.
        let (ox, oy, side) = self.plate_bounds();
        let plate_bg = mix_packed(pal.bg, pal.bg_deep, 55);
        let plate_border = mix_packed(pal.mid, pal.bg_deep, 70);
        canvas.rect(ox, oy, side, side, plate_bg);
        canvas.rect(ox, oy, side, 1, plate_border);
        canvas.rect(ox, oy + side - 1, side, 1, plate_border);
        canvas.rect(ox, oy, 1, side, plate_border);
        canvas.rect(ox + side - 1, oy, 1, side, plate_border);

        // Luminous sand ramp derived from active theme.
        let ramp = [plate_bg, mix_packed(pal.accent2, plate_bg, 45), pal.accent, pal.cyan, pal.fg];
        let segs = ramp.len() - 1;
        let tw = usize::from(self.w);
        let th = usize::from(self.h);

        let y0 = oy.max(0) as usize;
        let y1 = (oy + side).min(h as i32).max(0) as usize;
        let x0 = ox.max(0) as usize;
        let x1 = (ox + side).min(w as i32).max(0) as usize;

        for y in y0..y1 {
            if y >= th {
                break;
            }
            let row = y * tw;
            let yi = y as i32;
            for x in x0..x1 {
                if x >= tw {
                    break;
                }
                let v = self.trail.get(row + x).copied().unwrap_or(0);
                if v < 10 {
                    continue;
                }
                let xi = x as i32;
                let scaled = usize::from(v) * segs * 16 / 255;
                let ri = (scaled / 16).min(segs - 1);
                let frac = (scaled - ri * 16).min(16) as u8;
                let col = if bayer_hit(xi, yi, frac) { ramp[ri + 1] } else { ramp[ri] };
                canvas.set(xi, yi, col);
            }
        }
    }
}
