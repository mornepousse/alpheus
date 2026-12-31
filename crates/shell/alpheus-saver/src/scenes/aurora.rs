//! `aurora` — modern fluid mesh-gradient aurora inspired by Apple / Linear / Stripe shaders.
//!
//! Blends four slowly orbiting luminous colour lobes (`accent`, `cyan`, `accent2`, `blue`) over
//! deep obsidian using smooth inverse-quadratic falloff and subtle Bayer 4×4 micro-dithering to
//! eliminate colour banding completely on CPU.

use alpheus_common::theme::rgb::Rgb;

use super::{Scene, SceneKind};
use crate::render::canvas::{Canvas, bayer_hit};
use crate::render::palette::{Palette, mix_packed, pack, unpack};

struct Lobe {
    x: f32,
    y: f32,
    inv_r2: f32,
    rgb: [f32; 3],
}

#[derive(Default)]
pub struct Aurora {
    w: u16,
    h: u16,
    time_s: f32,
    seed: f32,
}

impl Scene for Aurora {
    fn kind(&self) -> SceneKind {
        SceneKind::Aurora
    }

    fn resize(&mut self, w: u16, h: u16, seed: u64) {
        self.w = w.max(1);
        self.h = h.max(1);
        self.time_s = 0.0;
        self.seed = ((seed & 0xFF) as f32) * 0.04;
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
        let t = self.time_s + self.seed;

        let to_f32 = |packed: u32| {
            let c = unpack(packed);
            [f32::from(c.0), f32::from(c.1), f32::from(c.2)]
        };

        let bg = to_f32(pal.bg_deep);
        let c_accent = to_f32(pal.accent);
        let c_cyan = to_f32(pal.cyan);
        let c_purple = to_f32(pal.accent2);
        let c_warm = to_f32(mix_packed(pal.orange, pal.accent2, 45));

        // Four drifting organic aurora light lobes forming a silky fluid mesh gradient.
        let r_big = min_dim * 0.56;
        let r_mid = min_dim * 0.44;
        let lobes = [
            Lobe {
                x: wf * (0.28 + 0.22 * (t * 0.27).sin()),
                y: hf * (0.36 + 0.20 * (t * 0.21).cos()),
                inv_r2: 1.0 / (r_big * r_big),
                rgb: c_accent,
            },
            Lobe {
                x: wf * (0.72 + 0.20 * (t * 0.23 + 1.4).cos()),
                y: hf * (0.44 + 0.22 * (t * 0.19 + 0.7).sin()),
                inv_r2: 1.0 / (r_big * r_big),
                rgb: c_cyan,
            },
            Lobe {
                x: wf * (0.50 + 0.28 * (t * 0.17 + 2.8).sin()),
                y: hf * (0.68 + 0.16 * (t * 0.25 + 1.9).cos()),
                inv_r2: 1.0 / (r_mid * r_mid),
                rgb: c_purple,
            },
            Lobe {
                x: wf * (0.44 + 0.26 * (t * 0.31 + 4.1).cos()),
                y: hf * (0.24 + 0.18 * (t * 0.29 + 3.2).sin()),
                inv_r2: 1.0 / (r_mid * r_mid),
                rgb: c_warm,
            },
        ];

        // Gentle vertical aurora veil warp for subtle silk curtains.
        let inv_w = 1.0 / wf.max(1.0);
        let inv_h = 1.0 / hf.max(1.0);

        for y in 0..h {
            let yf = y as f32;
            let yn = yf * inv_h;
            let yi = y as i32;
            let y_wave = (yn * 2.5 - t * 0.18).sin() * 0.8 + t * 0.32;
            let mut dy2 = [0.0_f32; 4];
            for (slot, lobe) in dy2.iter_mut().zip(&lobes) {
                let dy = (yf - lobe.y) * 1.25;
                *slot = dy * dy;
            }

            for x in 0..w {
                let xf = x as f32;
                let xn = xf * inv_w;
                let xi = x as i32;

                // Subtle curtain undulation.
                let curtain = ((xn * 5.2 + y_wave).sin() * 0.5 + 0.5) * 0.28 + 0.72;

                let mut sr = bg[0] * 1.45;
                let mut sg = bg[1] * 1.45;
                let mut sb = bg[2] * 1.45;
                let mut sw = 1.45_f32;

                for (lobe, &lobe_dy2) in lobes.iter().zip(&dy2) {
                    let dx = xf - lobe.x;
                    let d2 = (dx * dx + lobe_dy2) * lobe.inv_r2;
                    let weight = (1.0 / (1.0 + d2 * d2 * 2.6)) * curtain;
                    sr += lobe.rgb[0] * weight;
                    sg += lobe.rgb[1] * weight;
                    sb += lobe.rgb[2] * weight;
                    sw += weight;
                }

                let inv = 1.0 / sw;
                // Quantize cleanly with 1-step Bayer micro-dithering to keep dark gradients silky.
                let dither_up = |val: f32| -> u8 {
                    let clamped = val.clamp(0.0, 255.0);
                    let base = clamped.floor();
                    let frac = ((clamped - base) * 16.0) as u8;
                    let out = if bayer_hit(xi, yi, frac) { base + 1.0 } else { base };
                    out.clamp(0.0, 255.0) as u8
                };
                let r = dither_up(sr * inv);
                let g = dither_up(sg * inv);
                let b = dither_up(sb * inv);
                canvas.set(xi, yi, pack(Rgb(r, g, b)));
            }
        }
    }
}
