//! `voronoi` — luminous crystalline Voronoi caustics (frosted glass / pool light web).
//!
//! Tracks smoothly drifting Voronoi sites on a 2×2 coarse field and illuminates the exact cell
//! ridge distance (`sqrt(d2) - sqrt(d1)`), producing crisp shimmering caustic webs with subtle
//! stained-glass interior tinting derived from the active theme.

use super::{Rng, Scene, SceneKind};
use crate::render::canvas::{Canvas, bayer_hit};
use crate::render::palette::{Palette, mix_packed};

const SITES: usize = 18;
const COARSE: usize = 2;

struct Site {
    x: f32,
    y: f32,
    vx: f32,
    vy: f32,
    tint: u8,
}

#[derive(Default)]
pub struct Voronoi {
    w: u16,
    h: u16,
    gw: usize,
    gh: usize,
    /// Per-coarse-cell `(edge_glow 0..=255, cell_tint 0..=2)`.
    edge: Vec<u8>,
    tint: Vec<u8>,
    sites: Vec<Site>,
}

impl Voronoi {
    fn compute_field(&mut self) {
        let (gw, gh) = (self.gw, self.gh);
        if gw == 0 || gh == 0 || self.sites.len() < 2 {
            return;
        }
        let scale_edge = 1.0 / ((gw.min(gh) as f32) * 0.085).max(2.0);
        for y in 0..gh {
            let yf = y as f32;
            let row = y * gw;
            for x in 0..gw {
                let xf = x as f32;
                let mut d1 = f32::MAX;
                let mut d2 = f32::MAX;
                let mut best_tint = 0u8;

                for s in &self.sites {
                    let dx = xf - s.x;
                    let dy = yf - s.y;
                    let d2_cur = dx * dx + dy * dy;
                    if d2_cur < d1 {
                        d2 = d1;
                        d1 = d2_cur;
                        best_tint = s.tint;
                    } else if d2_cur < d2 {
                        d2 = d2_cur;
                    }
                }

                // Ridge proximity: `0` right on the caustic boundary, growing smoothly inward.
                let ridge = ((d2.sqrt() - d1.sqrt()) * scale_edge).clamp(0.0, 1.0);
                // Invert & sharpen so luminous caustic filaments glow along every Voronoi border.
                let inv = 1.0 - ridge;
                let glow = (inv * inv * inv * 255.0) as u8;
                let idx = row + x;
                if let Some(es) = self.edge.get_mut(idx) {
                    *es = glow;
                }
                if let Some(ts) = self.tint.get_mut(idx) {
                    *ts = best_tint;
                }
            }
        }
    }
}

impl Scene for Voronoi {
    fn kind(&self) -> SceneKind {
        SceneKind::Voronoi
    }

    fn resize(&mut self, w: u16, h: u16, seed: u64) {
        self.w = w.max(1);
        self.h = h.max(1);
        self.gw = (usize::from(self.w) / COARSE).clamp(1, 320);
        self.gh = (usize::from(self.h) / COARSE).clamp(1, 180);
        let len = self.gw * self.gh;
        self.edge = vec![0; len];
        self.tint = vec![0; len];

        let mut rng = Rng::new(seed ^ 0x40A0_0013);
        let gwf = self.gw as f32;
        let ghf = self.gh as f32;
        self.sites.clear();
        for i in 0..SITES {
            let angle = (rng.range(628) as f32) * 0.01;
            let speed = 5.5 + (rng.range(60) as f32) * 0.12;
            self.sites.push(Site {
                x: (rng.range(1000) as f32) * 0.001 * gwf,
                y: (rng.range(1000) as f32) * 0.001 * ghf,
                vx: angle.cos() * speed,
                vy: angle.sin() * speed,
                tint: (i % 3) as u8,
            });
        }
        self.compute_field();
    }

    fn step(&mut self, dt_ms: u32) {
        let dt = (dt_ms.min(120) as f32) * 0.001;
        let gwf = self.gw as f32;
        let ghf = self.gh as f32;
        for s in &mut self.sites {
            s.x += s.vx * dt;
            s.y += s.vy * dt;
            if s.x < 0.0 {
                s.x = 0.0;
                s.vx = s.vx.abs();
            } else if s.x >= gwf {
                s.x = (gwf - 0.1).max(0.0);
                s.vx = -s.vx.abs();
            }
            if s.y < 0.0 {
                s.y = 0.0;
                s.vy = s.vy.abs();
            } else if s.y >= ghf {
                s.y = (ghf - 0.1).max(0.0);
                s.vy = -s.vy.abs();
            }
        }
        self.compute_field();
    }

    fn draw(&self, canvas: &mut Canvas, pal: &Palette) {
        let cw = usize::from(canvas.width());
        let ch = usize::from(canvas.height());
        if self.gw == 0 || self.gh == 0 {
            canvas.clear(pal.bg_deep);
            return;
        }

        // Three precomputed frosted-glass cell ramps with glowing caustic edges.
        let b0 = mix_packed(pal.blue, pal.bg_deep, 14);
        let b1 = mix_packed(pal.purple, pal.bg_deep, 14);
        let b2 = mix_packed(pal.cyan, pal.bg_deep, 12);
        let caustic_mid = pal.accent;
        let caustic_hi = pal.cyan;
        let caustic_peak = pal.fg;
        let ramps = [
            [b0, mix_packed(caustic_mid, b0, 48), caustic_mid, caustic_hi, caustic_peak],
            [b1, mix_packed(caustic_mid, b1, 48), caustic_mid, caustic_hi, caustic_peak],
            [b2, mix_packed(caustic_mid, b2, 48), caustic_mid, caustic_hi, caustic_peak],
        ];
        let segs = ramps[0].len() - 1;

        for y in 0..ch {
            let sy = (y * self.gh / ch.max(1)).min(self.gh - 1);
            let row = sy * self.gw;
            let yi = y as i32;
            for x in 0..cw {
                let sx = (x * self.gw / cw.max(1)).min(self.gw - 1);
                let idx = row + sx;
                let g = self.edge.get(idx).copied().unwrap_or(0);
                let t = usize::from(self.tint.get(idx).copied().unwrap_or(0)).min(2);
                let xi = x as i32;

                let ramp = &ramps[t];
                let scaled = usize::from(g) * segs * 16 / 255;
                let ri = (scaled / 16).min(segs - 1);
                let frac = (scaled - ri * 16).min(16) as u8;
                let col = if bayer_hit(xi, yi, frac) { ramp[ri + 1] } else { ramp[ri] };
                canvas.set(xi, yi, col);
            }
        }
    }
}
