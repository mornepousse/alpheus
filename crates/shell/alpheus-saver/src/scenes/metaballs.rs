//! `metaballs` — liquid glass / chrome metaballs with analytical 3D specular shading.
//!
//! Seven smooth implicit-surface drops merge and separate with fluid surface tension, lit by an
//! analytical normal derived directly from the scalar potential gradient (`nx, ny, nz`) for
//! modern liquid-glass rim reflections in the active theme's palette.

use super::{Rng, Scene, SceneKind};
use crate::render::canvas::{Canvas, bayer_hit};
use crate::render::palette::{Palette, mix_packed};

struct Blob {
    /// Orbit centre, amplitudes, frequencies & phase in normalized screen space.
    fx: f32,
    fy: f32,
    px: f32,
    py: f32,
    ax: f32,
    ay: f32,
    radius_frac: f32,
}

#[derive(Default)]
pub struct Metaballs {
    w: u16,
    h: u16,
    time_s: f32,
    blobs: Vec<Blob>,
}

impl Scene for Metaballs {
    fn kind(&self) -> SceneKind {
        SceneKind::Metaballs
    }

    fn resize(&mut self, w: u16, h: u16, seed: u64) {
        self.w = w.max(1);
        self.h = h.max(1);
        self.time_s = 0.0;
        let mut rng = Rng::new(seed ^ 0x4E7A_0010);

        self.blobs.clear();
        for i in 0..7 {
            let rf = if i < 2 {
                0.145
            } else if i < 5 {
                0.115
            } else {
                0.088
            };
            self.blobs.push(Blob {
                fx: 0.24 + (rng.range(40) as f32) * 0.008,
                fy: 0.20 + (rng.range(40) as f32) * 0.008,
                px: (rng.range(628) as f32) * 0.01,
                py: (rng.range(628) as f32) * 0.01,
                ax: 0.24 + (rng.range(14) as f32) * 0.01,
                ay: 0.22 + (rng.range(14) as f32) * 0.01,
                radius_frac: rf,
            });
        }
    }

    fn step(&mut self, dt_ms: u32) {
        self.time_s += (dt_ms.min(200) as f32) * 0.001;
    }

    fn draw(&self, canvas: &mut Canvas, pal: &Palette) {
        let w = usize::from(self.w);
        let h = usize::from(self.h);
        if w == 0 || h == 0 {
            return;
        }
        let wf = w as f32;
        let hf = h as f32;
        let min_dim = wf.min(hf).max(16.0);
        let t = self.time_s;

        // Evaluate current blob positions once per frame.
        let mut pos = [(0.0_f32, 0.0_f32, 1.0_f32); 7];
        for (slot, b) in pos.iter_mut().zip(&self.blobs) {
            let bx = wf * (0.5 + b.ax * (t * b.fx + b.px).sin());
            let by = hf * (0.5 + b.ay * (t * b.fy + b.py).cos());
            let r = min_dim * b.radius_frac;
            *slot = (bx, by, r * r);
        }
        let count = self.blobs.len().min(pos.len());

        // Liquid-glass shading palette derived from the active theme.
        let aura = mix_packed(pal.accent2, pal.bg_deep, 24);
        let deep = mix_packed(pal.accent2, pal.bg, 62);
        let body = pal.accent;
        let rim = pal.cyan;
        let spec_col = pal.fg;
        let ramp = [deep, body, rim, spec_col];
        let segs = ramp.len() - 1;

        for y in 0..h {
            let yf = y as f32;
            let yi = y as i32;
            let mut row_dy = [(0.0_f32, 0.0_f32); 7];
            for (slot, &(_, by, _)) in row_dy.iter_mut().zip(&pos[..count]) {
                let dy = yf - by;
                *slot = (dy, dy * dy + 12.0);
            }

            for x in 0..w {
                let xf = x as f32;
                let xi = x as i32;

                let mut field = 0.0_f32;
                let mut gx = 0.0_f32;
                let mut gy = 0.0_f32;

                for (&(bx, _, r2), &(dy, dy2_pad)) in pos[..count].iter().zip(&row_dy[..count]) {
                    let dx = xf - bx;
                    let d2 = dx * dx + dy2_pad;
                    let inv = r2 / d2;
                    field += inv;
                    // Analytical gradient of `r² / d²` gives smooth 3D liquid surface normal.
                    let g_scale = inv / d2;
                    gx += dx * g_scale;
                    gy += dy * g_scale;
                }

                if field < 0.72 {
                    canvas.set(xi, yi, pal.bg_deep);
                } else if field < 1.0 {
                    // Soft ambient glass halo right outside the liquid boundary.
                    let halo = (((field - 0.72) / 0.28) * 10.0) as u8;
                    canvas.set(xi, yi, pal.bg_deep);
                    canvas.set_dither(xi, yi, aura, halo);
                } else {
                    // Inside the liquid drop: derive pseudo-3D normal and Fresnel rim + specular.
                    let gz = (field - 0.92).max(0.05) * 0.055;
                    let inv_len = 1.0 / (gx * gx + gy * gy + gz * gz).sqrt().max(1e-5);
                    let nx = gx * inv_len;
                    let ny = gy * inv_len;
                    let nz = gz * inv_len;

                    // Upper-left key light + subtle lower-right rim light + glossy Fresnel edge.
                    let key = (-nx * 0.55 - ny * 0.65 + nz * 0.52).max(0.0);
                    let back_rim = (nx * 0.50 + ny * 0.55 + nz * 0.20).max(0.0) * 0.22;
                    let spec = key.powi(6) * 0.95;
                    let fresnel = (1.0 - nz).powi(2) * 0.45;
                    let lum = (0.14 + key * 0.50 + back_rim + fresnel + spec).clamp(0.0, 1.0);

                    let scaled = (lum * (segs as f32) * 16.0) as usize;
                    let idx = (scaled / 16).min(segs - 1);
                    let frac = (scaled - idx * 16).min(16) as u8;
                    let col = if bayer_hit(xi, yi, frac) { ramp[idx + 1] } else { ramp[idx] };
                    canvas.set(xi, yi, col);
                }
            }
        }
    }
}
