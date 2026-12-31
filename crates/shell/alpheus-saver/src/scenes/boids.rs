//! `boids` — minimalist starling murmuration flock (Craig Reynolds rules).
//!
//! Over two hundred lightweight particles follow local separation, alignment, and cohesion around
//! a gently meandering attractor, painting silky organic dusk ribbons on a decaying phosphor
//! trail buffer in the active theme's colours.

use super::{Rng, Scene, SceneKind};
use crate::render::canvas::{Canvas, bayer_hit};
use crate::render::palette::{Palette, mix_packed};

const FLOCK: usize = 210;

#[derive(Clone, Copy)]
struct Boid {
    x: f32,
    y: f32,
    vx: f32,
    vy: f32,
    accent_bit: u8,
}

#[derive(Default)]
pub struct Boids {
    w: u16,
    h: u16,
    time_s: f32,
    boids: Vec<Boid>,
    /// Persistent trail intensity (`0..=255`) at canvas resolution.
    trail: Vec<u8>,
    /// Per-pixel tint selector (`0` = primary accent, `1` = cyan).
    tint: Vec<u8>,
}

impl Boids {
    fn stamp(&mut self, x: i32, y: i32, val: u8, tint: u8) {
        if x < 0 || y < 0 {
            return;
        }
        let (ux, uy) = (x as usize, y as usize);
        let (w, h) = (usize::from(self.w), usize::from(self.h));
        if ux < w && uy < h {
            let idx = uy * w + ux;
            if let Some(cell) = self.trail.get_mut(idx) {
                *cell = (*cell).max(val);
            }
            if let Some(t) = self.tint.get_mut(idx) {
                *t = tint;
            }
        }
    }
}

impl Scene for Boids {
    fn kind(&self) -> SceneKind {
        SceneKind::Boids
    }

    fn resize(&mut self, w: u16, h: u16, seed: u64) {
        self.w = w.max(1);
        self.h = h.max(1);
        self.time_s = 0.0;
        let len = usize::from(self.w) * usize::from(self.h);
        self.trail = vec![0; len];
        self.tint = vec![0; len];

        let mut rng = Rng::new(seed ^ 0xB01D_5002);
        let wf = f32::from(self.w);
        let hf = f32::from(self.h);
        self.boids.clear();
        self.boids.reserve(FLOCK);
        for i in 0..FLOCK {
            let angle = (rng.range(628) as f32) * 0.01;
            let speed = 32.0 + (rng.range(26) as f32);
            self.boids.push(Boid {
                x: wf * (0.2 + (rng.range(600) as f32) * 0.001),
                y: hf * (0.2 + (rng.range(600) as f32) * 0.001),
                vx: angle.cos() * speed,
                vy: angle.sin() * speed,
                accent_bit: (i & 1) as u8,
            });
        }
        // Brief warm-up so frame 0 already shows cohesive curved ribbons.
        for _ in 0..16 {
            self.step(33);
        }
    }

    fn step(&mut self, dt_ms: u32) {
        let dt = (dt_ms.min(80) as f32) * 0.001;
        self.time_s += dt;

        // Smooth trail fade for airy murmuration ribbons.
        let decay = ((dt * 310.0) as u8).clamp(4, 28);
        for px in &mut self.trail {
            *px = px.saturating_sub(decay);
        }

        let wf = f32::from(self.w).max(16.0);
        let hf = f32::from(self.h).max(16.0);
        let scale = wf.min(hf);
        let visual_r = (scale * 0.14).clamp(12.0, 56.0);
        let visual_r2 = visual_r * visual_r;
        let sep_r = (visual_r * 0.34).max(4.5);
        let sep_r2 = sep_r * sep_r;
        let min_speed = (scale * 0.16).clamp(14.0, 48.0);
        let max_speed = (scale * 0.34).clamp(28.0, 96.0);

        // Gently orbiting focal point keeps the flock gliding naturally across the frame.
        let goal_x = wf * (0.5 + 0.28 * (self.time_s * 0.31).sin());
        let goal_y = hf * (0.5 + 0.24 * (self.time_s * 0.43 + 1.1).cos());

        let n = self.boids.len();
        let mut forces = [(0.0_f32, 0.0_f32); FLOCK];

        for i in 0..n {
            let b = self.boids[i];
            let mut sep_x = 0.0_f32;
            let mut sep_y = 0.0_f32;
            let mut ali_x = 0.0_f32;
            let mut ali_y = 0.0_f32;
            let mut coh_x = 0.0_f32;
            let mut coh_y = 0.0_f32;
            let mut neighbors = 0.0_f32;

            for (j, other) in self.boids.iter().enumerate() {
                if i == j {
                    continue;
                }
                let dx = other.x - b.x;
                let dy = other.y - b.y;
                let d2 = dx * dx + dy * dy;
                if d2 < visual_r2 && d2 > 1e-4 {
                    neighbors += 1.0;
                    ali_x += other.vx;
                    ali_y += other.vy;
                    coh_x += other.x;
                    coh_y += other.y;
                    if d2 < sep_r2 {
                        let inv = 1.0 / d2.max(1.0);
                        sep_x -= dx * inv;
                        sep_y -= dy * inv;
                    }
                }
            }

            let mut fx = sep_x * 260.0;
            let mut fy = sep_y * 260.0;
            if neighbors > 0.0 {
                let inv_n = 1.0 / neighbors;
                fx += (ali_x * inv_n - b.vx) * 2.1;
                fy += (ali_y * inv_n - b.vy) * 2.1;
                fx += (coh_x * inv_n - b.x) * 1.15;
                fy += (coh_y * inv_n - b.y) * 1.15;
            }

            // Gentle pull toward the drifting attractor + soft border steering.
            fx += (goal_x - b.x) * 0.52;
            fy += (goal_y - b.y) * 0.52;

            let margin = scale * 0.12;
            if b.x < margin {
                fx += (margin - b.x) * 6.0;
            } else if b.x > wf - margin {
                fx -= (b.x - (wf - margin)) * 6.0;
            }
            if b.y < margin {
                fy += (margin - b.y) * 6.0;
            } else if b.y > hf - margin {
                fy -= (b.y - (hf - margin)) * 6.0;
            }

            if let Some(slot) = forces.get_mut(i) {
                *slot = (fx, fy);
            }
        }

        // Integrate motion and stamp sleek 2-pixel wing streaks onto the trail buffer.
        for i in 0..n {
            let (fx, fy) = forces.get(i).copied().unwrap_or((0.0, 0.0));
            let Some(b) = self.boids.get_mut(i) else {
                continue;
            };
            b.vx += fx * dt;
            b.vy += fy * dt;
            let speed = (b.vx * b.vx + b.vy * b.vy).sqrt().max(1e-3);
            let clamped = speed.clamp(min_speed, max_speed);
            b.vx = b.vx / speed * clamped;
            b.vy = b.vy / speed * clamped;

            let prev_x = b.x;
            let prev_y = b.y;
            b.x = (b.x + b.vx * dt).clamp(1.0, (wf - 2.0).max(1.0));
            b.y = (b.y + b.vy * dt).clamp(1.0, (hf - 2.0).max(1.0));

            let x0 = prev_x.round() as i32;
            let y0 = prev_y.round() as i32;
            let x1 = b.x.round() as i32;
            let y1 = b.y.round() as i32;
            let bit = b.accent_bit;
            let mx = i32::midpoint(x0, x1);
            let my = i32::midpoint(y0, y1);
            self.stamp(mx, my, 175, bit);
            self.stamp(x1, y1, 255, bit);
        }
    }

    fn draw(&self, canvas: &mut Canvas, pal: &Palette) {
        let cw = usize::from(canvas.width());
        let ch = usize::from(canvas.height());
        let tw = usize::from(self.w);
        let th = usize::from(self.h);
        canvas.clear(pal.bg_deep);
        if cw == 0 || ch == 0 || tw == 0 || th == 0 {
            return;
        }

        let ramp_a = [pal.bg_deep, mix_packed(pal.accent2, pal.bg_deep, 45), pal.accent, pal.fg];
        let ramp_b = [pal.bg_deep, mix_packed(pal.blue, pal.bg_deep, 48), pal.cyan, pal.fg];
        let segs = ramp_a.len() - 1;

        let max_y = ch.min(th);
        let max_x = cw.min(tw);
        for y in 0..max_y {
            let row = y * tw;
            let yi = y as i32;
            for x in 0..max_x {
                let idx = row + x;
                let v = self.trail.get(idx).copied().unwrap_or(0);
                if v < 12 {
                    continue;
                }
                let xi = x as i32;
                let ramp = if self.tint.get(idx).copied().unwrap_or(0) == 0 { &ramp_a } else { &ramp_b };
                let scaled = usize::from(v) * segs * 16 / 255;
                let ri = (scaled / 16).min(segs - 1);
                let frac = (scaled - ri * 16).min(16) as u8;
                let col = if bayer_hit(xi, yi, frac) { ramp[ri + 1] } else { ramp[ri] };
                canvas.set(xi, yi, col);
            }
        }
    }
}
