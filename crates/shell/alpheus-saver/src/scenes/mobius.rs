//! `mobius` — luminous 3D wireframe Möbius ribbon inspired by Stripe / Linear / Vercel visuals.
//!
//! Renders a twisted non-orientable 3D Möbius strip built from parallel glowing longitudinal
//! strands and fine cross-ribs, depth-sorted from back to front with smooth atmospheric fog
//! into `bg_deep`.

use std::f32::consts::TAU;

use super::{Scene, SceneKind};
use crate::render::canvas::Canvas;
use crate::render::palette::{Palette, mix_packed};

const U_STEPS: usize = 72;
const V_STRANDS: usize = 9;
const MAX_SEGS: usize = U_STEPS * V_STRANDS + U_STEPS / 2;

#[derive(Clone, Copy)]
struct Segment {
    x0: i32,
    y0: i32,
    x1: i32,
    y1: i32,
    depth: f32,
    col: u32,
    bold: bool,
}

impl Segment {
    const EMPTY: Self = Segment { x0: 0, y0: 0, x1: 0, y1: 0, depth: 0.0, col: 0, bold: false };
}

#[derive(Default)]
pub struct Mobius {
    w: u16,
    h: u16,
    time_s: f32,
    seed: f32,
}

impl Mobius {
    /// Evaluates a point on the rotated 3D Möbius strip and projects to `(sx, sy, depth_z)`.
    fn eval(u: f32, v: f32, rot: (f32, f32, f32, f32), view: (f32, f32, f32)) -> (f32, f32, f32) {
        let (sin_x, cos_x, sin_y, cos_y) = rot;
        let (cx, cy, scale) = view;

        let half_u = u * 0.5;
        let rad = 1.0 + v * half_u.cos();
        let x0 = rad * u.cos();
        let y0 = rad * u.sin();
        let z0 = v * half_u.sin();

        // Rotate around X then Y.
        let y1 = y0 * cos_x - z0 * sin_x;
        let z1 = y0 * sin_x + z0 * cos_x;

        let x2 = x0 * cos_y + z1 * sin_y;
        let z2 = -x0 * sin_y + z1 * cos_y;

        let persp = 1.0 / (3.35 - z2);
        let sx = cx + x2 * persp * scale * 2.1;
        let sy = cy + y1 * persp * scale * 2.1;
        (sx, sy, z2)
    }
}

impl Scene for Mobius {
    fn kind(&self) -> SceneKind {
        SceneKind::Mobius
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

        let wf = w as f32;
        let hf = h as f32;
        let t = self.time_s + self.seed;
        let (sin_x, cos_x) = (0.72 + (t * 0.27).sin() * 0.32).sin_cos();
        let (sin_y, cos_y) = (t * 0.42).sin_cos();
        let rot = (sin_x, cos_x, sin_y, cos_y);
        let view = (wf * 0.5, hf * 0.5, wf.min(hf) * 0.44);

        // Subtle soft glow behind the ribbon core.
        canvas.dither_glow(w / 2, h / 2, (w.min(h) * 38) / 100, mix_packed(pal.accent, pal.bg_deep, 14), 5);

        let mut segs = [Segment::EMPTY; MAX_SEGS];
        let mut count = 0usize;
        let half_width = 0.42_f32;
        let rib_base = mix_packed(pal.accent2, pal.mid, 55);

        // 1. Longitudinal glowing strands along the Möbius surface.
        for si in 0..V_STRANDS {
            let frac = (si as f32) / ((V_STRANDS - 1) as f32);
            let v = (frac * 2.0 - 1.0) * half_width;
            let is_rim = si == 0 || si == V_STRANDS - 1;
            let strand_hue = if is_rim { pal.cyan } else { mix_packed(pal.accent, pal.accent2, (frac * 100.0) as u16) };

            let mut prev = Self::eval(0.0, v, rot, view);
            for ui in 1..=U_STEPS {
                let u = (ui as f32) / (U_STEPS as f32) * TAU;
                // At `u = TAU`, `(u, v)` meets `(0, -v)` seamlessly thanks to the half-twist.
                let cur = Self::eval(u, v, rot, view);
                let z = f32::midpoint(prev.2, cur.2);
                let fog = (((z + 1.35) / 2.7).clamp(0.14, 1.0) * 100.0) as u16;
                let col = if is_rim && z > 0.55 { mix_packed(pal.fg, strand_hue, 55) } else { mix_packed(strand_hue, pal.bg_deep, fog) };
                if let Some(slot) = segs.get_mut(count) {
                    *slot = Segment {
                        x0: prev.0.round() as i32,
                        y0: prev.1.round() as i32,
                        x1: cur.0.round() as i32,
                        y1: cur.1.round() as i32,
                        depth: z,
                        col,
                        bold: is_rim && z > 0.25,
                    };
                    count += 1;
                }
                prev = cur;
            }
        }

        // 2. Subtle transverse ribs every 2 steps for crisp 3D twist perception.
        for ui in (0..U_STEPS).step_by(2) {
            let u = (ui as f32) / (U_STEPS as f32) * TAU;
            let p0 = Self::eval(u, -half_width, rot, view);
            let p1 = Self::eval(u, half_width, rot, view);
            let z = f32::midpoint(p0.2, p1.2);
            let fog = (((z + 1.35) / 2.7).clamp(0.10, 0.65) * 100.0) as u16;
            if let Some(slot) = segs.get_mut(count) {
                *slot = Segment {
                    x0: p0.0.round() as i32,
                    y0: p0.1.round() as i32,
                    x1: p1.0.round() as i32,
                    y1: p1.1.round() as i32,
                    depth: z - 0.02,
                    col: mix_packed(rib_base, pal.bg_deep, fog),
                    bold: false,
                };
                count += 1;
            }
        }

        segs[..count].sort_by(|a, b| a.depth.total_cmp(&b.depth));
        for s in &segs[..count] {
            canvas.line(s.x0, s.y0, s.x1, s.y1, s.col);
            if s.bold {
                canvas.line(s.x0, s.y0 + 1, s.x1, s.y1 + 1, s.col);
            }
        }
    }
}
