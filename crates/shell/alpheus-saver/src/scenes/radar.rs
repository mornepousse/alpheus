//! `radar` — minimalist Lidar / Sonar instrument display inspired by Teenage Engineering.
//!
//! A razor-sharp sweeping beam rotates across a calibrated polar dial, leaving a Bayer-dithered
//! phosphor wedge that illuminates subtle topographic terrain rings and triggers expanding ping
//! echoes as it crosses drifting contacts.

use std::f32::consts::{PI, TAU};

use super::{Rng, Scene, SceneKind};
use crate::render::canvas::{Canvas, bayer_hit};
use crate::render::palette::{Palette, mix_packed};

const CONTACTS: usize = 16;

struct Contact {
    /// Polar coordinates: normalized radius `0.15..0.92`, angle `0..TAU`.
    r: f32,
    angle: f32,
    dr: f32,
    da: f32,
    /// Echo glow intensity `0.0..=1.0`, refreshed when the sweep beam passes over.
    glow: f32,
    /// Accent colour selector (`0` = accent, `1` = cyan).
    kind: u8,
}

#[derive(Default)]
pub struct Radar {
    w: u16,
    h: u16,
    beam_angle: f32,
    time_s: f32,
    contacts: Vec<Contact>,
}

impl Radar {
    /// Shortest positive angular lag behind `beam` (`0..TAU`).
    #[inline]
    fn angular_lag(beam: f32, theta: f32) -> f32 {
        (beam - theta).rem_euclid(TAU)
    }
}

impl Scene for Radar {
    fn kind(&self) -> SceneKind {
        SceneKind::Radar
    }

    fn resize(&mut self, w: u16, h: u16, seed: u64) {
        self.w = w.max(1);
        self.h = h.max(1);
        self.time_s = 0.0;
        let mut rng = Rng::new(seed ^ 0xAADA_0017);
        self.beam_angle = (rng.range(628) as f32) * 0.01;

        self.contacts.clear();
        self.contacts.reserve(CONTACTS);
        for i in 0..CONTACTS {
            let angle = (rng.range(628) as f32) * 0.01;
            let lag = Self::angular_lag(self.beam_angle, angle);
            let init_glow = (1.0 - lag / 1.8).clamp(0.0, 1.0);
            self.contacts.push(Contact {
                r: 0.18 + (rng.range(720) as f32) * 0.001,
                angle,
                dr: ((rng.range(200) as f32) - 100.0) * 0.00012,
                da: ((rng.range(200) as f32) - 100.0) * 0.00035,
                glow: init_glow,
                kind: (i & 1) as u8,
            });
        }
    }

    fn step(&mut self, dt_ms: u32) {
        let dt = (dt_ms.min(120) as f32) * 0.001;
        let prev_beam = self.beam_angle;
        let step_angle = dt * 1.15;
        self.beam_angle = (self.beam_angle + step_angle).rem_euclid(TAU);
        self.time_s += dt;

        for c in &mut self.contacts {
            c.r += c.dr * dt;
            if c.r < 0.16 || c.r > 0.90 {
                c.dr = -c.dr;
                c.r = c.r.clamp(0.16, 0.90);
            }
            c.angle = (c.angle + c.da * dt).rem_euclid(TAU);

            // Detect when the rotating beam sweeps across `c.angle`.
            let lag_prev = Self::angular_lag(prev_beam, c.angle);
            let lag_now = Self::angular_lag(self.beam_angle, c.angle);
            if lag_now < step_angle * 1.4 && (lag_prev > PI || lag_prev >= lag_now) {
                c.glow = 1.0;
            } else {
                c.glow = (c.glow - dt * 0.24).max(0.0);
            }
        }
    }

    fn draw(&self, canvas: &mut Canvas, pal: &Palette) {
        let w = i32::from(canvas.width());
        let h = i32::from(canvas.height());
        canvas.clear(pal.bg_deep);
        if w < 24 || h < 24 {
            return;
        }

        let cx = w / 2;
        let cy = h / 2;
        let max_r = (w.min(h) * 43) / 100;
        if max_r < 8 {
            return;
        }
        let max_rf = max_r as f32;
        let cxf = cx as f32;
        let cyf = cy as f32;

        // 1. Sweeping phosphor wedge + subtle lidar contour ripples inside the beam wake.
        let wedge_span = 1.05_f32;
        let wedge_col = mix_packed(pal.accent, pal.bg_deep, 52);
        let contour_col = mix_packed(pal.cyan, pal.bg_deep, 72);

        let y0 = (cy - max_r).max(0);
        let y1 = (cy + max_r).min(h - 1);
        let x0 = (cx - max_r).max(0);
        let x1 = (cx + max_r).min(w - 1);
        let r2_max = max_rf * max_rf;

        for y in y0..=y1 {
            let dy = (y as f32) - cyf;
            let dy2 = dy * dy;
            for x in x0..=x1 {
                let dx = (x as f32) - cxf;
                let d2 = dx * dx + dy2;
                if d2 > r2_max || d2 < 4.0 {
                    continue;
                }
                let theta = dy.atan2(dx).rem_euclid(TAU);
                let lag = Self::angular_lag(self.beam_angle, theta);
                if lag < wedge_span {
                    let fade = (1.0 - lag / wedge_span).powi(2);
                    let r_norm = d2.sqrt() / max_rf;
                    // Subtle lidar terrain contour rings revealed inside the sweep wake.
                    let terrain = (r_norm * 14.0 + (theta * 3.0 + self.time_s * 0.2).sin() * 1.1).sin().abs();
                    if terrain < 0.14 && fade > 0.22 {
                        let d = ((fade * 14.0) as u8).min(16);
                        if bayer_hit(x, y, d) {
                            canvas.set(x, y, contour_col);
                        }
                    } else {
                        let d = ((fade * 11.0) as u8).min(16);
                        if bayer_hit(x, y, d) {
                            canvas.set(x, y, wedge_col);
                        }
                    }
                }
            }
        }

        // 2. Precision dial rings, cardinal crosshairs, and 24 outer degree ticks.
        let grid_col = mix_packed(pal.mid, pal.bg_deep, 68);
        let outer_col = mix_packed(pal.fg_dim, pal.mid, 55);
        for ring_i in 1..=4 {
            let rr = (max_r * ring_i) / 4;
            let col = if ring_i == 4 { outer_col } else { grid_col };
            canvas.ring(cx, cy, rr, col);
        }
        canvas.line(cx - max_r, cy, cx + max_r, cy, grid_col);
        canvas.line(cx, cy - max_r, cx, cy + max_r, grid_col);

        for tick in 0..24 {
            let a = (tick as f32) * (TAU / 24.0);
            let inner = if tick % 6 == 0 { max_rf - 5.0 } else { max_rf - 2.5 };
            let (s, c) = a.sin_cos();
            canvas.line(
                (cxf + c * inner).round() as i32,
                (cyf + s * inner).round() as i32,
                (cxf + c * max_rf).round() as i32,
                (cyf + s * max_rf).round() as i32,
                outer_col,
            );
        }

        // 3. Crisp leading sweep needle.
        let (bs, bc) = self.beam_angle.sin_cos();
        canvas.line(cx, cy, (cxf + bc * max_rf).round() as i32, (cyf + bs * max_rf).round() as i32, pal.fg);

        // 4. Drifting lidar echoes with expanding ping rings.
        for c in &self.contacts {
            if c.glow < 0.04 {
                continue;
            }
            let (s, cs) = c.angle.sin_cos();
            let px = (cxf + cs * c.r * max_rf).round() as i32;
            let py = (cyf + s * c.r * max_rf).round() as i32;
            let base_col = if c.kind == 0 { pal.accent } else { pal.cyan };
            let col = mix_packed(base_col, pal.bg_deep, (c.glow * 100.0) as u16);

            // Expanding ping ring immediately after beam contact.
            if c.glow > 0.55 {
                let age = 1.0 - (c.glow - 0.55) / 0.45;
                let ping_r = (2.0 + age * 7.0).round() as i32;
                let ping_col = mix_packed(base_col, pal.bg_deep, ((1.0 - age) * 80.0) as u16);
                canvas.ring(px, py, ping_r, ping_col);
            }

            canvas.dither_glow(px, py, 5, col, (c.glow * 10.0) as u8);
            canvas.circle(px, py, if c.glow > 0.7 { 2 } else { 1 }, col);
            if c.glow > 0.78 {
                canvas.set(px, py, pal.fg);
            }
        }

        // Central sensor hub.
        canvas.circle(cx, cy, 2, pal.accent);
        canvas.set(cx, cy, pal.fg);
    }
}
