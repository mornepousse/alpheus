//! `torus` — iconic 3D rotating lit torus rendered in crisp Bayer 4×4 ordered dithering
//! (*Return of the Obra Dinn* / 1-bit Macintosh / `asciiglow` aesthetic).
//!
//! Computes exact parametric 3D surface normals, Z-buffer occlusion and Phong specular lighting,
//! then quantizes luminance through a 4-tone Bayer dither ramp derived from the active theme.

use super::{Scene, SceneKind};
use crate::render::canvas::{Canvas, bayer_hit};
use crate::render::palette::{Palette, mix_packed};

#[derive(Default)]
pub struct Torus {
    w: u16,
    h: u16,
    angle_a: f32,
    angle_b: f32,
    zbuf: Vec<f32>,
    lbuf: Vec<u8>,
}

impl Scene for Torus {
    fn kind(&self) -> SceneKind {
        SceneKind::Torus
    }

    fn resize(&mut self, w: u16, h: u16, seed: u64) {
        self.w = w.max(1);
        self.h = h.max(1);
        self.angle_a = ((seed & 0xFF) as f32) * 0.02;
        self.angle_b = (((seed >> 8) & 0xFF) as f32) * 0.02;
        let len = usize::from(self.w) * usize::from(self.h);
        self.zbuf = vec![0.0; len];
        self.lbuf = vec![0; len];
    }

    fn step(&mut self, dt_ms: u32) {
        let dt = (dt_ms.min(200) as f32) * 0.001;
        // Calm, hypnotic dual-axis tumble.
        self.angle_a = (self.angle_a + dt * 0.62) % std::f32::consts::TAU;
        self.angle_b = (self.angle_b + dt * 0.37) % std::f32::consts::TAU;

        let w = usize::from(self.w);
        let h = usize::from(self.h);
        if w < 4 || h < 4 {
            return;
        }
        self.zbuf.fill(0.0);
        self.lbuf.fill(0);

        let (sin_a, cos_a) = self.angle_a.sin_cos();
        let (sin_b, cos_b) = self.angle_b.sin_cos();

        let r_minor = 1.0_f32;
        let r_major = 2.15_f32;
        let k2 = 5.4_f32;
        // Scale torus to fill ~68% of the shorter screen dimension.
        let min_dim = (w.min(h) as f32).max(16.0);
        let k1 = min_dim * k2 * 0.145;
        let cx = w as f32 * 0.5;
        let cy = h as f32 * 0.5;

        // Dense parametric sweep so there are zero pinholes even at 640×360.
        let theta_steps = (min_dim * 1.1).clamp(72.0, 260.0) as usize;
        let phi_steps = (min_dim * 1.9).clamp(120.0, 420.0) as usize;
        let d_theta = std::f32::consts::TAU / theta_steps as f32;
        let d_phi = std::f32::consts::TAU / phi_steps as f32;

        // Normalized directional light (upper-left-front).
        let (lx, ly, lz) = (-0.42_f32, -0.58_f32, -0.70_f32);

        for ti in 0..theta_steps {
            let theta = ti as f32 * d_theta;
            let (sin_t, cos_t) = theta.sin_cos();
            let circle_x = r_major + r_minor * cos_t;
            let circle_y = r_minor * sin_t;

            for pi in 0..phi_steps {
                let phi = pi as f32 * d_phi;
                let (sin_p, cos_p) = phi.sin_cos();

                // 3D rotated position.
                let x = circle_x * (cos_b * cos_p + sin_a * sin_b * sin_p) - circle_y * cos_a * sin_b;
                let y = circle_x * (sin_b * cos_p - sin_a * cos_b * sin_p) + circle_y * cos_a * cos_b;
                let z = k2 + cos_a * circle_x * sin_p + circle_y * sin_a;
                let ooz = 1.0 / z;

                let xp = (cx + k1 * ooz * x) as i32;
                let yp = (cy + k1 * ooz * y) as i32;
                if xp < 0 || yp < 0 || (xp as usize) >= w || (yp as usize) >= h {
                    continue;
                }
                let idx = (yp as usize) * w + (xp as usize);
                if self.zbuf.get(idx).is_some_and(|&prev| ooz <= prev) {
                    continue;
                }

                // Exact rotated outward surface normal.
                let nx = cos_t * (cos_b * cos_p + sin_a * sin_b * sin_p) - sin_t * cos_a * sin_b;
                let ny = cos_t * (sin_b * cos_p - sin_a * cos_b * sin_p) + sin_t * cos_a * cos_b;
                let nz = cos_a * cos_t * sin_p + sin_t * sin_a;

                let diffuse = (nx * lx + ny * ly + nz * lz).max(0.0);
                // Specular highlight for crisp metallic sheen.
                let spec = diffuse.powi(5) * 0.65;
                // Subtle rim light around the silhouette edge.
                let rim = (1.0 - nz.abs()).powi(2) * 0.22;
                let lum = (0.08 + diffuse * 0.78 + spec + rim).clamp(0.0, 1.0);

                if let Some(zslot) = self.zbuf.get_mut(idx) {
                    *zslot = ooz;
                }
                if let Some(lslot) = self.lbuf.get_mut(idx) {
                    // Store `1..=255` (`0` = empty background).
                    *lslot = (1.0 + lum * 254.0) as u8;
                }
            }
        }
    }

    fn draw(&self, canvas: &mut Canvas, pal: &Palette) {
        let w = usize::from(self.w);
        let h = usize::from(self.h);
        canvas.clear(pal.bg_deep);

        // Subtle sparse corner registration ticks for an architectural 1-bit look.
        let tick = pal.mid;
        if w >= 40 && h >= 40 {
            let m = 10_i32;
            let wi = w as i32;
            let hi = h as i32;
            for &(cx, cy) in &[(m, m), (wi - m - 1, m), (m, hi - m - 1), (wi - m - 1, hi - m - 1)] {
                canvas.rect(cx - 2, cy, 5, 1, tick);
                canvas.rect(cx, cy - 2, 1, 5, tick);
            }
        }

        // 5-stop dithered tone ramp: deep shadow → mid → accent2 → accent → crisp white highlight.
        let ramp = [mix_packed(pal.mid, pal.bg_deep, 50), mix_packed(pal.accent2, pal.mid, 55), pal.accent, pal.cyan, pal.fg];
        let segs = ramp.len() - 1;

        for y in 0..h {
            let row = y * w;
            let yi = y as i32;
            for x in 0..w {
                let lum = self.lbuf.get(row + x).copied().unwrap_or(0);
                if lum == 0 {
                    continue;
                }
                let scaled = usize::from(lum - 1) * segs * 16 / 254;
                let idx = (scaled / 16).min(segs - 1);
                let frac = (scaled - idx * 16).min(16) as u8;
                let col = if bayer_hit(x as i32, yi, frac) { ramp[idx + 1] } else { ramp[idx] };
                canvas.set(x as i32, yi, col);
            }
        }
    }
}
