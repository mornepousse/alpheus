//! `blackhole` — minimalist Gargantua-style gravitational lens & accretion disk.
//!
//! Renders a pure black event horizon ringed by a razor-sharp photon sphere, relativistic
//! Doppler-brightened accretion disk with upper and lower gravitationally lensed arches, and a
//! subtle Einstein-lensed starfield in the active theme's palette.

use super::{Rng, Scene, SceneKind};
use crate::render::canvas::{Canvas, bayer_hit};
use crate::render::palette::{Palette, mix_packed};

const STARS: usize = 150;

struct Star {
    /// Coordinates relative to screen centre in units of `min_dim` (`-1.2..=1.2`).
    x: f32,
    y: f32,
    bright: u8,
}

#[derive(Default)]
pub struct Blackhole {
    w: u16,
    h: u16,
    time_s: f32,
    stars: Vec<Star>,
}

impl Scene for Blackhole {
    fn kind(&self) -> SceneKind {
        SceneKind::Blackhole
    }

    fn resize(&mut self, w: u16, h: u16, seed: u64) {
        self.w = w.max(1);
        self.h = h.max(1);
        self.time_s = 0.0;
        let mut rng = Rng::new(seed ^ 0xB1AC_401E);
        self.stars.clear();
        self.stars.reserve(STARS);
        for _ in 0..STARS {
            let x = (rng.range(2400) as f32) * 0.001 - 1.2;
            let y = (rng.range(1600) as f32) * 0.001 - 0.8;
            let bright = (rng.range(3)) as u8;
            self.stars.push(Star { x, y, bright });
        }
    }

    fn step(&mut self, dt_ms: u32) {
        self.time_s += (dt_ms.min(200) as f32) * 0.001;
    }

    fn draw(&self, canvas: &mut Canvas, pal: &Palette) {
        let w = usize::from(canvas.width());
        let h = usize::from(canvas.height());
        if w == 0 || h == 0 {
            return;
        }
        let wf = w as f32;
        let hf = h as f32;
        let cx = wf * 0.5;
        let cy = hf * 0.5;
        let scale = wf.min(hf).max(16.0);
        let inv_scale = 1.0 / scale;
        let t = self.time_s;

        // Subtle dark void + theme-harmonized relativistic plasma ramp.
        let void_col = mix_packed(pal.bg_deep, 0xFF00_0000, 35);
        let deep_glow = mix_packed(pal.accent2, pal.bg_deep, 30);
        let warm_mid = mix_packed(pal.orange, pal.accent, 65);
        let hot_core = mix_packed(pal.yellow, pal.fg, 55);
        let ramp = [pal.bg_deep, deep_glow, pal.accent, warm_mid, hot_core, pal.fg];
        let segs = ramp.len() - 1;

        // Gentle orbital tilt oscillation.
        let tilt = 0.14 + (t * 0.18).sin() * 0.05;
        let cos_t = tilt.cos();
        let sin_t = tilt.sin();

        // Event horizon shadow radius in normalized `min_dim` units.
        let r_shadow = 0.175_f32;
        let r_photon = 0.192_f32;

        for y in 0..h {
            let yi = y as i32;
            let raw_y = (y as f32 - cy) * inv_scale;
            for x in 0..w {
                let xi = x as i32;
                let raw_x = (x as f32 - cx) * inv_scale;

                // Rotate into disk-aligned coordinates.
                let px = raw_x * cos_t - raw_y * sin_t;
                let py = raw_x * sin_t + raw_y * cos_t;

                let r2 = px * px + py * py;
                let r = r2.sqrt();

                // Relativistic Doppler beaming: left side approaches observer -> brighter.
                let doppler = (1.0 - (px / (r + 0.14)) * 0.42).clamp(0.45, 1.48);

                // 1. Primary horizontal accretion disk (elliptically foreshortened).
                let disk_y = py * 4.8;
                let disk_r = (px * px + disk_y * disk_y).sqrt();
                let disk_band = if disk_r > r_shadow * 0.92 && disk_r < 0.62 {
                    let radial = (1.0 - ((disk_r - 0.20) / 0.42).clamp(0.0, 1.0)).powi(2);
                    let vert = (-((py / (0.022 + disk_r * 0.065)).powi(2))).exp();
                    let angle = (py * 4.8).atan2(px);
                    let swirl = 0.76 + 0.24 * (angle * 3.0 - t * 1.45 + disk_r * 16.0).sin();
                    radial * vert * swirl * 1.25
                } else {
                    0.0
                };

                // 2. Gravitationally lensed upper & lower arches (light from the back of the disk).
                let arch_dist = (r - 0.215).abs();
                let arch_band = if r >= r_shadow * 0.96 {
                    let ring_fall = (-((arch_dist / 0.062).powi(2))).exp();
                    // Stronger above and below the shadow, gently fading into the equatorial disk.
                    let polar_weight = (py.abs() / (r + 0.001)).powf(0.65);
                    let angle = py.atan2(px);
                    let shimmer = 0.80 + 0.20 * (angle * 4.0 + t * 1.1 - r * 14.0).sin();
                    ring_fall * polar_weight * shimmer * 0.82
                } else {
                    0.0
                };

                // 3. Razor-sharp photon ring right at the critical orbit.
                let photon = (-(((r - r_photon) / 0.011).powi(2))).exp() * 0.95;

                // 4. Soft ambient gravitational corona.
                let corona = (0.016 / (r2 + 0.022)).min(0.42);

                // Inside the event horizon: only the front portion of the accretion disk crosses in front.
                let lum = if r < r_shadow {
                    let front_disk = if py > -0.025 { disk_band * 1.05 } else { 0.0 };
                    let edge_bleed = ((r / r_shadow).powi(10)) * photon * 0.45;
                    (front_disk * doppler + edge_bleed).clamp(0.0, 1.0)
                } else {
                    ((disk_band + arch_band + photon + corona) * doppler).clamp(0.0, 1.0)
                };

                if r < r_shadow && lum < 0.04 {
                    canvas.set(xi, yi, void_col);
                } else if lum < 0.015 {
                    canvas.set(xi, yi, pal.bg_deep);
                } else {
                    let scaled = (lum * (segs as f32) * 16.0) as usize;
                    let idx = (scaled / 16).min(segs - 1);
                    let frac = (scaled - idx * 16).min(16) as u8;
                    let col = if bayer_hit(xi, yi, frac) { ramp[idx + 1] } else { ramp[idx] };
                    canvas.set(xi, yi, col);
                }
            }
        }

        // Overlay Einstein-lensed background stars outside the event horizon.
        let einstein_r2 = 0.036_f32;
        let star_cols = [mix_packed(pal.fg_dim, pal.bg_deep, 55), pal.fg_dim, pal.fg];
        let drift_x = (t * 0.012).sin() * 0.06;
        let drift_y = (t * 0.009).cos() * 0.04;
        for s in &self.stars {
            let sx = s.x + drift_x;
            let sy = s.y + drift_y;
            let r = (sx * sx + sy * sy).sqrt().max(0.02);
            // Gravitational deflection pushes apparent star positions outward around the lens.
            let r_lensed = f32::midpoint(r, (r * r + 4.0 * einstein_r2).sqrt());
            if r_lensed <= r_shadow * 1.18 {
                continue;
            }
            let ratio = r_lensed / r;
            let px = (cx + sx * ratio * scale).round() as i32;
            let py = (cy + sy * ratio * scale).round() as i32;
            if let Some(existing) = canvas.get(px, py)
                && existing == pal.bg_deep
            {
                let col = star_cols[usize::from(s.bright).min(2)];
                canvas.set(px, py, col);
            }
        }
    }
}
