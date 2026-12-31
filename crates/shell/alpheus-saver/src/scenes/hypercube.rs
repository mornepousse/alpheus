//! `hypercube` — minimalist 4D rotating tesseract projected to 2D.
//!
//! Rotates a 4-dimensional hypercube (`16` vertices, `32` edges) simultaneously across the `XW`,
//! `YZ`, and `XZ` planes so its inner and outer cells smoothly invert through each other, with
//! edge colour encoding 4D depth `w` (`accent2` ↔ `cyan`) and depth-sorted luminous vertices.

use super::{Scene, SceneKind};
use crate::render::canvas::Canvas;
use crate::render::palette::{Palette, mix_packed};

const VERTICES: usize = 16;
const EDGES: usize = 32;

/// Builds the 32 edge index pairs of a 4D hypercube (vertices differing in exactly 1 bit).
const fn build_edges() -> [(usize, usize); EDGES] {
    let mut out = [(0usize, 0usize); EDGES];
    let mut k = 0;
    let mut a = 0;
    while a < VERTICES {
        let mut bit = 0;
        while bit < 4 {
            let b = a | (1 << bit);
            if b > a && k < EDGES {
                out[k] = (a, b);
                k += 1;
            }
            bit += 1;
        }
        a += 1;
    }
    out
}

const EDGE_LIST: [(usize, usize); EDGES] = build_edges();

#[derive(Default)]
pub struct Hypercube {
    w: u16,
    h: u16,
    time_s: f32,
    seed: f32,
}

impl Hypercube {
    /// Projects all 16 vertices of the rotating 4D tesseract into `(sx, sy, depth_z, w_norm)`.
    fn project(&self) -> [(f32, f32, f32, f32); VERTICES] {
        let wf = f32::from(self.w);
        let hf = f32::from(self.h);
        let cx = wf * 0.5;
        let cy = hf * 0.5;
        let scale = wf.min(hf).max(16.0) * 0.48;

        let t = self.time_s + self.seed;
        let (sxw, cxw) = (t * 0.52).sin_cos();
        let (syz, cyz) = (t * 0.37).sin_cos();
        let (sxz, cxz) = (t * 0.29).sin_cos();
        let (sxy, cxy) = (t * 0.19).sin_cos();

        let mut out = [(0.0_f32, 0.0_f32, 0.0_f32, 0.0_f32); VERTICES];
        for (i, slot) in out.iter_mut().enumerate() {
            let mut x = if i & 1 != 0 { 1.0_f32 } else { -1.0 };
            let mut y = if i & 2 != 0 { 1.0_f32 } else { -1.0 };
            let mut z = if i & 4 != 0 { 1.0_f32 } else { -1.0 };
            let mut w = if i & 8 != 0 { 1.0_f32 } else { -1.0 };

            // 4D rotation in XW plane (causes the hypnotic inside-out tesseract inversion).
            let nx = x * cxw - w * sxw;
            let nw = x * sxw + w * cxw;
            x = nx;
            w = nw;

            // 4D rotation in YZ plane.
            let ny = y * cyz - z * syz;
            let nz = y * syz + z * cyz;
            y = ny;
            z = nz;

            // 3D rotations in XZ and XY planes.
            let nx2 = x * cxz - z * sxz;
            let nz2 = x * sxz + z * cxz;
            x = nx2;
            z = nz2;

            let nx3 = x * cxy - y * sxy;
            let ny3 = x * sxy + y * cxy;
            x = nx3;
            y = ny3;

            // Perspective projection 4D -> 3D.
            let p4 = 1.0 / (3.1 - w);
            let x3 = x * p4;
            let y3 = y * p4;
            let z3 = z * p4;

            // Perspective projection 3D -> 2D.
            let p3 = 1.0 / (2.5 - z3);
            let sx = cx + x3 * p3 * scale * 2.2;
            let sy = cy + y3 * p3 * scale * 2.2;
            let w_norm = (w * 0.5 + 0.5).clamp(0.0, 1.0);
            *slot = (sx, sy, z3, w_norm);
        }
        out
    }
}

impl Scene for Hypercube {
    fn kind(&self) -> SceneKind {
        SceneKind::Hypercube
    }

    fn resize(&mut self, w: u16, h: u16, seed: u64) {
        self.w = w.max(1);
        self.h = h.max(1);
        self.time_s = 0.0;
        self.seed = ((seed & 0xFF) as f32) * 0.04;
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

        // Subtle dark central aura behind the 4D geometry.
        let aura = mix_packed(pal.accent2, pal.bg_deep, 16);
        canvas.dither_glow(w / 2, h / 2, (w.min(h) * 42) / 100, aura, 6);

        let pts = self.project();

        // Sort edges back-to-front by average 3D depth `z`.
        let mut order: [usize; EDGES] = core::array::from_fn(|i| i);
        order.sort_by(|&ea, &eb| {
            let (a0, a1) = EDGE_LIST[ea];
            let (b0, b1) = EDGE_LIST[eb];
            let za = f32::midpoint(pts[a0].2, pts[a1].2);
            let zb = f32::midpoint(pts[b0].2, pts[b1].2);
            za.total_cmp(&zb)
        });

        for ei in order {
            let (a, b) = EDGE_LIST[ei];
            let (ax, ay, az, aw) = pts[a];
            let (bx, by, bz, bw) = pts[b];
            let z_avg = f32::midpoint(az, bz);
            let w_avg = f32::midpoint(aw, bw);

            let hue = mix_packed(pal.cyan, pal.accent2, (w_avg * 100.0) as u16);
            let depth_pct = (((z_avg + 0.65) / 1.3).clamp(0.22, 1.0) * 100.0) as u16;
            let col = mix_packed(hue, pal.bg_deep, depth_pct);

            let (x0, y0) = (ax.round() as i32, ay.round() as i32);
            let (x1, y1) = (bx.round() as i32, by.round() as i32);
            canvas.line(x0, y0, x1, y1, col);
            // Slightly bolder stroke for foreground 4D edges.
            if z_avg > 0.12 {
                canvas.line(x0 + 1, y0, x1 + 1, y1, col);
            }
        }

        // Draw luminous vertices sorted back-to-front.
        let mut v_order: [usize; VERTICES] = core::array::from_fn(|i| i);
        v_order.sort_by(|&a, &b| pts[a].2.total_cmp(&pts[b].2));

        let node_r = (w.min(h) / 110).clamp(1, 3);
        for vi in v_order {
            let (vx, vy, vz, vw) = pts[vi];
            let xi = vx.round() as i32;
            let yi = vy.round() as i32;
            let hue = mix_packed(pal.cyan, pal.accent2, (vw * 100.0) as u16);
            let r = if vz > 0.15 { node_r + 1 } else { node_r };
            if vz > 0.0 {
                canvas.dither_glow(xi, yi, r * 3 + 2, hue, 6);
            }
            canvas.circle(xi, yi, r, hue);
            if vz > 0.05 {
                canvas.set(xi, yi, pal.fg);
            }
        }
    }
}
