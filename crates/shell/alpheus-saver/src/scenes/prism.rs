//! `prism` — optical glass prism dispersing white light into the 7 alpheus theme hues.
//!
//! A crisp translucent triangular prism gently breathes at centre screen while an incoming white
//! light beam refracts internally and emerges as a luminous 7-band spectrum (`red` through
//! `purple`) with Bayer-dithered caustics and floating dust motes that ignite inside the beams.

use super::{Rng, Scene, SceneKind};
use crate::render::canvas::{Canvas, bayer_hit};
use crate::render::palette::{Palette, mix_packed};

const MOTES: usize = 64;

struct Mote {
    x: f32,
    y: f32,
    vx: f32,
    vy: f32,
    phase: f32,
}

#[derive(Default)]
pub struct Prism {
    w: u16,
    h: u16,
    time_s: f32,
    motes: Vec<Mote>,
}

impl Prism {
    /// Signed distance to a line segment `ab`, returning `(dist, t_along_segment)`.
    #[inline]
    fn seg_dist(px: f32, py: f32, ax: f32, ay: f32, bx: f32, by: f32) -> (f32, f32) {
        let abx = bx - ax;
        let aby = by - ay;
        let apx = px - ax;
        let apy = py - ay;
        let denom = (abx * abx + aby * aby).max(1e-5);
        let t = ((apx * abx + apy * aby) / denom).clamp(0.0, 1.0);
        let dx = px - (ax + abx * t);
        let dy = py - (ay + aby * t);
        ((dx * dx + dy * dy).sqrt(), t)
    }

    /// 2D cross product `(b - a) x (p - a)`.
    #[inline]
    fn cross(ax: f32, ay: f32, bx: f32, by: f32, px: f32, py: f32) -> f32 {
        (bx - ax) * (py - ay) - (by - ay) * (px - ax)
    }

    /// Distance to an infinite ray starting at `(ox, oy)` in unit direction `(dx, dy)` (`t >= 0`).
    #[inline]
    fn ray_dist(px: f32, py: f32, ox: f32, oy: f32, dx: f32, dy: f32) -> Option<(f32, f32)> {
        let vx = px - ox;
        let vy = py - oy;
        let along = vx * dx + vy * dy;
        if along < 0.0 {
            return None;
        }
        let perp = (vx * dy - vy * dx).abs();
        Some((perp, along))
    }
}

impl Scene for Prism {
    fn kind(&self) -> SceneKind {
        SceneKind::Prism
    }

    fn resize(&mut self, w: u16, h: u16, seed: u64) {
        self.w = w.max(1);
        self.h = h.max(1);
        self.time_s = 0.0;
        let mut rng = Rng::new(seed ^ 0x9A15_0007);
        self.motes.clear();
        self.motes.reserve(MOTES);
        for _ in 0..MOTES {
            self.motes.push(Mote {
                x: (rng.range(1000) as f32) * 0.001,
                y: (rng.range(1000) as f32) * 0.001,
                vx: ((rng.range(200) as f32) - 100.0) * 0.00018,
                vy: -0.008 - (rng.range(100) as f32) * 0.00015,
                phase: (rng.range(628) as f32) * 0.01,
            });
        }
    }

    fn step(&mut self, dt_ms: u32) {
        let dt = (dt_ms.min(120) as f32) * 0.001;
        self.time_s += dt;
        for m in &mut self.motes {
            m.x = (m.x + m.vx * dt).rem_euclid(1.0);
            m.y = (m.y + m.vy * dt).rem_euclid(1.0);
        }
    }

    fn draw(&self, canvas: &mut Canvas, pal: &Palette) {
        let w = usize::from(canvas.width());
        let h = usize::from(canvas.height());
        if w == 0 || h == 0 {
            return;
        }
        let wf = w as f32;
        let hf = h as f32;
        let cx = wf * 0.44;
        let cy = hf * 0.54;
        let r = wf.min(hf).max(16.0) * 0.25;
        let t = self.time_s;

        // Gentle breathing prism angle (`±0.11 rad`).
        let sway = (t * 0.38).sin() * 0.11;
        let vert = |angle: f32| {
            let a = angle + sway;
            (cx + a.cos() * r, cy + a.sin() * r)
        };
        // Equilateral triangle pointing upward.
        let top = vert(-std::f32::consts::FRAC_PI_2);
        let right = vert(std::f32::consts::FRAC_PI_6);
        let left = vert(5.0 * std::f32::consts::FRAC_PI_6);

        // Incoming white beam hits the midpoint of the left face.
        let hit_in = (f32::midpoint(top.0, left.0), f32::midpoint(top.1, left.1));
        let beam_start = (0.0_f32, hit_in.1 + (hit_in.0 * 0.22));
        // Exit point on the right face (refracted slightly downward inside the glass).
        let exit_mid = (top.0 * 0.42 + right.0 * 0.58, top.1 * 0.42 + right.1 * 0.58);

        // Seven theme spectrum rays fanning out from the right face.
        let spectrum = [pal.red, pal.orange, pal.yellow, pal.green, pal.cyan, pal.blue, pal.purple];
        let mut rays = [(0.0_f32, 0.0_f32, 1.0_f32, 0.0_f32, 0u32); 7];
        for (i, (&col, slot)) in spectrum.iter().zip(&mut rays).enumerate() {
            let frac = (i as f32) / 6.0;
            // Exit origin slides slightly along the right face for physical chromatic spread.
            let ox = top.0 * (0.48 - frac * 0.16) + right.0 * (0.52 + frac * 0.16);
            let oy = top.1 * (0.48 - frac * 0.16) + right.1 * (0.52 + frac * 0.16);
            let angle = -0.10 + frac * 0.48 + sway * 1.45;
            *slot = (ox, oy, angle.cos(), angle.sin(), col);
        }

        let glass_fill = mix_packed(pal.cyan, pal.bg, 14);
        let glass_edge = mix_packed(pal.fg, pal.cyan, 65);
        let glass_inner = mix_packed(pal.fg, pal.bg, 38);
        let max_len = wf.max(hf);
        let beam_thick = (r * 0.065).max(1.2);
        let edge_thick = (r * 0.028).max(1.0);

        for y in 0..h {
            let yf = y as f32;
            let yi = y as i32;
            for x in 0..w {
                let xf = x as f32;
                let xi = x as i32;

                // Point-in-triangle test (clockwise / counter-clockwise invariant).
                let c0 = Self::cross(top.0, top.1, right.0, right.1, xf, yf);
                let c1 = Self::cross(right.0, right.1, left.0, left.1, xf, yf);
                let c2 = Self::cross(left.0, left.1, top.0, top.1, xf, yf);
                let inside = (c0 >= 0.0 && c1 >= 0.0 && c2 >= 0.0) || (c0 <= 0.0 && c1 <= 0.0 && c2 <= 0.0);

                // Distance to the 3 glass edges.
                let (d_e0, _) = Self::seg_dist(xf, yf, top.0, top.1, right.0, right.1);
                let (d_e1, _) = Self::seg_dist(xf, yf, right.0, right.1, left.0, left.1);
                let (d_e2, _) = Self::seg_dist(xf, yf, left.0, left.1, top.0, top.1);
                let edge_d = d_e0.min(d_e1).min(d_e2);

                let mut col = pal.bg_deep;

                if inside {
                    // Subtle frosted-glass prism body + internal spreading white beam.
                    let sheen = (((yf - top.1) / (r * 1.8)).clamp(0.0, 1.0) * 8.0) as u8;
                    col = if bayer_hit(xi, yi, sheen) { glass_fill } else { pal.bg_deep };
                    let (d_int, seg_t) = Self::seg_dist(xf, yf, hit_in.0, hit_in.1, exit_mid.0, exit_mid.1);
                    let spread = beam_thick * (1.0 + seg_t * 3.4);
                    if d_int < spread {
                        let dither = (((1.0 - d_int / spread) * 14.0) as u8).min(16);
                        if bayer_hit(xi, yi, dither) {
                            col = glass_inner;
                        }
                    }
                } else {
                    // 1. Incoming white light beam from left edge to the prism.
                    let (d_in, _) = Self::seg_dist(xf, yf, beam_start.0, beam_start.1, hit_in.0, hit_in.1);
                    if d_in < beam_thick * 2.8 {
                        let core = (1.0 - d_in / (beam_thick * 2.8)).clamp(0.0, 1.0);
                        let density = (core * core * 18.0) as u8;
                        if core > 0.62 {
                            col = pal.fg;
                        } else if bayer_hit(xi, yi, density.min(16)) {
                            col = pal.fg_dim;
                        }
                    }

                    // 2. Seven dispersed spectrum rays emerging to the right.
                    let mut best_strength = 0.0_f32;
                    let mut best_col = pal.bg_deep;
                    for &(ox, oy, dx, dy, rcol) in &rays {
                        if let Some((perp, along)) = Self::ray_dist(xf, yf, ox, oy, dx, dy) {
                            let width = beam_thick * (1.05 + (along / max_len) * 8.5);
                            if perp < width {
                                let profile = 1.0 - perp / width;
                                let fade = (1.0 - (along / (max_len * 0.95)).powi(2)).clamp(0.15, 1.0);
                                let strength = profile * profile * fade;
                                if strength > best_strength {
                                    best_strength = strength;
                                    best_col = rcol;
                                }
                            }
                        }
                    }
                    if best_strength > 0.03 {
                        let density = ((best_strength * 18.0) as u8).min(16);
                        if best_strength > 0.72 {
                            col = mix_packed(pal.fg, best_col, 35);
                        } else if bayer_hit(xi, yi, density) {
                            col = best_col;
                        }
                    }
                }

                // Crisp luminous glass edges + impact sparkle on left face.
                if edge_d < edge_thick * 1.4 {
                    let edge_a = ((1.0 - edge_d / (edge_thick * 1.4)) * 16.0) as u8;
                    if edge_d < edge_thick * 0.65 || bayer_hit(xi, yi, edge_a) {
                        col = glass_edge;
                    }
                }

                canvas.set(xi, yi, col);
            }
        }

        // Bright optical entry flare + floating dust motes ignited by the spectrum rays.
        canvas.dither_glow(hit_in.0.round() as i32, hit_in.1.round() as i32, (r * 0.14) as i32, pal.fg, 12);

        for m in &self.motes {
            let mx = m.x * wf;
            let my = m.y * hf;
            let px = mx.round() as i32;
            let py = my.round() as i32;
            let pulse = (t * 2.1 + m.phase).sin() * 0.5 + 0.5;
            if pulse < 0.25 {
                continue;
            }
            if let Some(bg_px) = canvas.get(px, py)
                && bg_px != pal.bg_deep
            {
                canvas.set(px, py, pal.fg);
            }
        }
    }
}
