//! `tunnel` — infinite curved hexagonal portal tunnel with depth fog.
//!
//! Twenty-two nested glowing hexagonal frames glide smoothly toward the viewer along a sinuous
//! curved path, linked by subtle perspective rails and atmospheric fog fading into `bg_deep`.

use std::f32::consts::TAU;

use super::{Scene, SceneKind};
use crate::render::canvas::Canvas;
use crate::render::palette::{Palette, mix_packed};

const RINGS: usize = 22;
const SIDES: usize = 6;

#[derive(Default)]
pub struct Tunnel {
    w: u16,
    h: u16,
    time_s: f32,
    seed: f32,
}

impl Tunnel {
    /// Projects the 6 vertices of a hexagonal ring at normalized depth `z` (`0.04..=1.0`).
    fn ring_vertices(&self, z: f32, t: f32) -> [(i32, i32); SIDES] {
        let wf = f32::from(self.w);
        let hf = f32::from(self.h);
        let min_dim = wf.min(hf).max(16.0);

        // Sinuous tunnel curvature increases smoothly with depth `z`.
        let curve = z * z;
        let cx = wf * 0.5 + (t * 0.55 + z * 2.1).sin() * wf * 0.16 * curve;
        let cy = hf * 0.5 + (t * 0.41 + z * 1.7 + 0.8).cos() * hf * 0.14 * curve;

        // Perspective projection: small at far `z = 1.0`, huge near `z -> 0`.
        let radius = (min_dim * 0.16) / (z + 0.08);
        let twist = t * 0.24 + z * 1.15;

        let mut pts = [(0i32, 0i32); SIDES];
        for (i, slot) in pts.iter_mut().enumerate() {
            let a = twist + (i as f32) * (TAU / (SIDES as f32));
            let (s, c) = a.sin_cos();
            *slot = ((cx + c * radius).round() as i32, (cy + s * radius).round() as i32);
        }
        pts
    }
}

impl Scene for Tunnel {
    fn kind(&self) -> SceneKind {
        SceneKind::Tunnel
    }

    fn resize(&mut self, w: u16, h: u16, seed: u64) {
        self.w = w.max(1);
        self.h = h.max(1);
        self.time_s = 0.0;
        self.seed = ((seed & 0xFF) as f32) * 0.05;
    }

    fn step(&mut self, dt_ms: u32) {
        self.time_s += (dt_ms.min(120) as f32) * 0.001;
    }

    fn draw(&self, canvas: &mut Canvas, pal: &Palette) {
        let w = i32::from(canvas.width());
        let h = i32::from(canvas.height());
        canvas.clear(pal.bg_deep);
        if w < 16 || h < 16 {
            return;
        }

        let t = self.time_s + self.seed;
        // Subtle vanishing-point glow in the distance.
        let vx = (f32::from(self.w) * (0.5 + 0.16 * (t * 0.55 + 2.1).sin())).round() as i32;
        let vy = (f32::from(self.h) * (0.5 + 0.14 * (t * 0.41 + 2.5).cos())).round() as i32;
        canvas.dither_glow(vx, vy, (w.min(h) * 24) / 100, mix_packed(pal.accent2, pal.bg_deep, 22), 7);

        // Continuous forward travel phase (`0.0..1.0` per ring slot).
        let travel = (t * 0.48).fract();
        let mut ring_pts = [[(0i32, 0i32); SIDES]; RINGS];
        let mut ring_z = [0.0_f32; RINGS];

        for i in 0..RINGS {
            // `i = 0` is farthest (`z ~ 1.0`), `i = RINGS - 1` is closest (`z -> 0.04`).
            let slot = ((RINGS - 1 - i) as f32 + (1.0 - travel)) / (RINGS as f32);
            let z = 0.04 + slot * 0.96;
            ring_z[i] = z;
            ring_pts[i] = self.ring_vertices(z, t);
        }

        // Draw back-to-front so foreground portal frames cleanly overlay distant ones.
        let rail_base = mix_packed(pal.accent2, pal.mid, 55);
        for i in 0..RINGS {
            let z = ring_z[i];
            let pts = ring_pts[i];
            let near = (1.0 - z).clamp(0.0, 1.0);
            let fog = (near.powf(1.35) * 100.0) as u16;

            // Connect subtle perspective guide rails from the previous (farther) ring.
            if i > 0 {
                let prev = ring_pts[i - 1];
                let rail_col = mix_packed(rail_base, pal.bg_deep, (fog * 55 / 100).max(8));
                for (&(px, py), &(qx, qy)) in prev.iter().zip(&pts) {
                    canvas.line(px, py, qx, qy, rail_col);
                }
            }

            // Alternate subtly between theme `accent` and `cyan` rings for rhythmic depth.
            let ring_hue = if (i + ((t * 0.48).floor() as usize)) & 1 == 0 { pal.accent } else { pal.cyan };
            let col = if near > 0.82 {
                mix_packed(pal.fg, ring_hue, ((near - 0.82) * 320.0).min(70.0) as u16)
            } else {
                mix_packed(ring_hue, pal.bg_deep, fog.max(10))
            };

            for k in 0..SIDES {
                let (x0, y0) = pts[k];
                let (x1, y1) = pts[(k + 1) % SIDES];
                canvas.line(x0, y0, x1, y1, col);
                if near > 0.55 {
                    canvas.line(x0, y0 + 1, x1, y1 + 1, col);
                }
            }

            // Crisp corner nodes on close rings.
            if near > 0.45 {
                let node_col = if near > 0.72 { pal.fg } else { col };
                for &(px, py) in &pts {
                    canvas.circle(px, py, if near > 0.75 { 2 } else { 1 }, node_col);
                }
            }
        }
    }
}
