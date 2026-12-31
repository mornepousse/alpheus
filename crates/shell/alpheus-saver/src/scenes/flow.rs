//! `flow` — silky curl-field particle ribbons inspired by macOS *Drift* / *Flux* / *Fidenza*.
//!
//! Hundreds of particles glide along a slowly evolving vector field and deposit pigment into a
//! persistent trail buffer that gently decays toward the background, painting luminous organic
//! currents across the screen in the active theme's palette.

use super::{Rng, Scene, SceneKind};
use crate::render::canvas::{Canvas, cos64, sin64};
use crate::render::palette::{Palette, mix_packed};

struct Particle {
    /// Fixed-point ×256 coordinates.
    x: i32,
    y: i32,
    age: u16,
    max_age: u16,
    /// Colour channel index (`0..=2`: accent / cyan / accent2).
    hue: u8,
}

#[derive(Default)]
pub struct Flow {
    w: u16,
    h: u16,
    /// Per-pixel trail intensity (`0..=255`) and dominant hue tag (`0..=2`).
    trail: Vec<u8>,
    hue_buf: Vec<u8>,
    particles: Vec<Particle>,
    rng: Option<Rng>,
    time_ms: u32,
    fade_acc_ms: u32,
}

impl Flow {
    fn rng_mut(&mut self) -> &mut Rng {
        self.rng.get_or_insert_with(|| Rng::new(7))
    }

    /// Vector-field angle (`0..64` matching `sin64`/`cos64`) at pixel `(px, py)` and time `t`.
    #[inline]
    fn angle(px: i32, py: i32, t: i32) -> i32 {
        let a = sin64((px * 2 + t) / 15) + cos64((py * 2 - t) / 17);
        let b = sin64(((px - py) * 2 + t / 2) / 23);
        (a + b / 2) / 4
    }

    fn respawn_particle(&mut self, idx: usize) {
        let wi = i32::from(self.w).max(1);
        let hi = i32::from(self.h).max(1);
        let x = self.rng_mut().range_i32(0, wi - 1) * 256;
        let y = self.rng_mut().range_i32(0, hi - 1) * 256;
        let max_age = (160 + self.rng_mut().range(260)) as u16;
        let hue = self.rng_mut().range(3) as u8;
        if let Some(p) = self.particles.get_mut(idx) {
            *p = Particle { x, y, age: 0, max_age, hue };
        }
    }
}

impl Scene for Flow {
    fn kind(&self) -> SceneKind {
        SceneKind::Flow
    }

    fn resize(&mut self, w: u16, h: u16, seed: u64) {
        self.w = w.max(1);
        self.h = h.max(1);
        self.time_ms = 0;
        self.fade_acc_ms = 0;
        let len = usize::from(self.w) * usize::from(self.h);
        self.trail = vec![0; len];
        self.hue_buf = vec![0; len];
        let mut rng = Rng::new(seed ^ 0xF10B_0002);

        let wi = i32::from(self.w);
        let hi = i32::from(self.h);
        let count = (len / 240).clamp(120, 950);
        self.particles.clear();
        for _ in 0..count {
            self.particles.push(Particle {
                x: rng.range_i32(0, wi.saturating_sub(1).max(0)) * 256,
                y: rng.range_i32(0, hi.saturating_sub(1).max(0)) * 256,
                age: rng.range(180) as u16,
                max_age: (180 + rng.range(240)) as u16,
                hue: rng.range(3) as u8,
            });
        }
        self.rng = Some(rng);
        // Pre-warm trails so the very first displayed frame already shows flowing silk ribbons.
        for _ in 0..28 {
            self.step(33);
        }
    }

    fn step(&mut self, dt_ms: u32) {
        let dt = dt_ms.min(120);
        self.time_ms = self.time_ms.wrapping_add(dt);
        self.fade_acc_ms = self.fade_acc_ms.saturating_add(dt);

        // Gentle exponential-like trail decay for silky persistence.
        while self.fade_acc_ms >= 36 {
            self.fade_acc_ms -= 36;
            for v in &mut self.trail {
                *v = v.saturating_sub((*v / 22).max(1));
            }
        }

        let w = usize::from(self.w);
        let h = usize::from(self.h);
        let max_x = i32::from(self.w) * 256;
        let max_y = i32::from(self.h) * 256;
        let t = (self.time_ms / 140) as i32;
        let speed = (dt as i32 * 5 / 32).max(1);

        let mut to_respawn = Vec::new();
        for (i, p) in self.particles.iter_mut().enumerate() {
            let px = (p.x / 256).clamp(0, i32::from(self.w).saturating_sub(1));
            let py = (p.y / 256).clamp(0, i32::from(self.h).saturating_sub(1));
            let ang = Self::angle(px, py, t);
            p.x += cos64(ang) * speed;
            p.y += sin64(ang) * speed;
            p.age = p.age.saturating_add(1);

            if p.x < 0 || p.x >= max_x || p.y < 0 || p.y >= max_y || p.age >= p.max_age {
                to_respawn.push(i);
                continue;
            }
            let nx = (p.x / 256) as usize;
            let ny = (p.y / 256) as usize;
            if nx < w && ny < h {
                let idx = ny * w + nx;
                // Smooth fade-in and fade-out over each particle's lifetime.
                let life_left = p.max_age.saturating_sub(p.age);
                let boost: u8 = if p.age < 16 || life_left < 20 { 95 } else { 195 };
                if let Some(slot) = self.trail.get_mut(idx) {
                    *slot = (*slot).max(boost);
                }
                if let Some(hslot) = self.hue_buf.get_mut(idx) {
                    *hslot = p.hue;
                }
            }
        }
        for i in to_respawn {
            self.respawn_particle(i);
        }
    }

    fn draw(&self, canvas: &mut Canvas, pal: &Palette) {
        let w = usize::from(self.w);
        let h = usize::from(self.h);

        // Precompute 3 luminous theme ribbons (each 8 brightness levels from `bg_deep` to `fg`).
        let bases = [pal.accent, pal.cyan, pal.accent2];
        let mut ramps = [[pal.bg_deep; 8]; 3];
        for (k, &base) in bases.iter().enumerate() {
            ramps[k] = [
                pal.bg_deep,
                mix_packed(base, pal.bg_deep, 18),
                mix_packed(base, pal.bg_deep, 35),
                mix_packed(base, pal.bg_deep, 54),
                mix_packed(base, pal.bg_deep, 74),
                base,
                mix_packed(pal.fg, base, 38),
                mix_packed(pal.fg, base, 72),
            ];
        }

        for y in 0..h {
            let row = y * w;
            let yi = y as i32;
            for x in 0..w {
                let idx = row + x;
                let v = self.trail.get(idx).copied().unwrap_or(0);
                if v < 8 {
                    canvas.set(x as i32, yi, pal.bg_deep);
                } else {
                    let hue = usize::from(self.hue_buf.get(idx).copied().unwrap_or(0)).min(2);
                    let level = (usize::from(v) * 7 / 255).min(7);
                    canvas.set(x as i32, yi, ramps[hue][level]);
                }
            }
        }
    }
}
