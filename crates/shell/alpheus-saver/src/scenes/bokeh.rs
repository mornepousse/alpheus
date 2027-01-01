//! `bokeh` — raindrops gliding across frosted glass backlit by soft abstract bokeh.
//!
//! Renders a dreamy soft-focus bokeh light field derived from the active theme palette on a 2×2
//! coarse field, overlaid with translucent water droplets that slide down with surface-tension
//! pauses, leave evaporating micro-trails, and refract brighter highlights inside each drop.

use super::{Rng, Scene, SceneKind};
use crate::render::canvas::{Canvas, bayer_hit};
use crate::render::palette::{Palette, mix_packed, pack, unpack};
use alpheus_common::theme::rgb::Rgb;

const ORBS: usize = 11;
const DROPS: usize = 30;
const TRAIL_DOTS: usize = 72;

struct BokehOrb {
    x: f32,
    y: f32,
    vx: f32,
    vy: f32,
    radius: f32,
    hue_idx: u8,
}

struct Drop {
    x: f32,
    y: f32,
    r: f32,
    speed: f32,
    wobble: f32,
    pause_s: f32,
}

#[derive(Clone, Copy)]
struct MicroDot {
    x: f32,
    y: f32,
    life: f32,
}

#[derive(Default)]
pub struct Bokeh {
    w: u16,
    h: u16,
    time_s: f32,
    rng: Option<Rng>,
    orbs: Vec<BokehOrb>,
    drops: Vec<Drop>,
    micros: Vec<MicroDot>,
    micro_cursor: usize,
}

impl Bokeh {
    fn spawn_drop(rng: &mut Rng, start_top: bool) -> Drop {
        Drop {
            x: (rng.range(960) as f32) * 0.001 + 0.02,
            y: if start_top { -0.04 - (rng.range(100) as f32) * 0.001 } else { (rng.range(1000) as f32) * 0.001 },
            r: 0.011 + (rng.range(15) as f32) * 0.0011,
            speed: 0.032 + (rng.range(55) as f32) * 0.0012,
            wobble: (rng.range(628) as f32) * 0.01,
            pause_s: (rng.range(120) as f32) * 0.01,
        }
    }
}

impl Scene for Bokeh {
    fn kind(&self) -> SceneKind {
        SceneKind::Bokeh
    }

    fn resize(&mut self, w: u16, h: u16, seed: u64) {
        self.w = w.max(1);
        self.h = h.max(1);
        self.time_s = 0.0;

        let mut rng = Rng::new(seed ^ 0xB04E_0025);
        self.orbs.clear();
        self.orbs.reserve(ORBS);
        for i in 0..ORBS {
            self.orbs.push(BokehOrb {
                x: (rng.range(1000) as f32) * 0.001,
                y: (rng.range(1000) as f32) * 0.001,
                vx: ((rng.range(200) as f32) - 100.0) * 0.00014,
                vy: ((rng.range(200) as f32) - 100.0) * 0.00010,
                radius: 0.13 + (rng.range(140) as f32) * 0.001,
                hue_idx: (i % 5) as u8,
            });
        }

        self.drops.clear();
        self.drops.reserve(DROPS);
        for _ in 0..DROPS {
            self.drops.push(Self::spawn_drop(&mut rng, false));
        }

        self.micros = vec![MicroDot { x: 0.0, y: 0.0, life: 0.0 }; TRAIL_DOTS];
        self.micro_cursor = 0;
        self.rng = Some(rng);
    }

    fn step(&mut self, dt_ms: u32) {
        let dt = (dt_ms.min(120) as f32) * 0.001;
        self.time_s += dt;
        let Some(mut rng) = self.rng else {
            return;
        };

        for o in &mut self.orbs {
            o.x = (o.x + o.vx * dt).rem_euclid(1.0);
            o.y = (o.y + o.vy * dt).rem_euclid(1.0);
        }

        for m in &mut self.micros {
            m.life = (m.life - dt * 0.22).max(0.0);
        }

        for d in &mut self.drops {
            if d.pause_s > 0.0 {
                d.pause_s = (d.pause_s - dt).max(0.0);
                // Slow creep even while holding surface tension.
                d.y += d.speed * 0.08 * dt;
            } else {
                let prev_y = d.y;
                d.y += d.speed * dt;
                d.x = (d.x + (self.time_s * 1.4 + d.wobble).sin() * 0.006 * dt).clamp(0.02, 0.98);
                // Occasionally pause briefly on the glass like real water droplets.
                if rng.range(1000) < 12 {
                    d.pause_s = 0.4 + (rng.range(140) as f32) * 0.01;
                }
                // Leave a tiny residual micro-droplet behind.
                if ((prev_y * 28.0) as i32) != ((d.y * 28.0) as i32) {
                    if let Some(slot) = self.micros.get_mut(self.micro_cursor) {
                        *slot = MicroDot { x: d.x, y: prev_y, life: 1.0 };
                    }
                    self.micro_cursor = (self.micro_cursor + 1) % TRAIL_DOTS;
                }
            }

            if d.y > 1.06 {
                *d = Self::spawn_drop(&mut rng, true);
            }
        }
        self.rng = Some(rng);
    }

    fn draw(&self, canvas: &mut Canvas, pal: &Palette) {
        let cw = usize::from(canvas.width());
        let ch = usize::from(canvas.height());
        if cw == 0 || ch == 0 {
            return;
        }
        let wf = cw as f32;
        let hf = ch as f32;
        let min_dim = wf.min(hf).max(16.0);

        let to_f32 = |packed: u32| {
            let c = unpack(packed);
            [f32::from(c.0), f32::from(c.1), f32::from(c.2)]
        };

        let bg = to_f32(pal.bg_deep);
        let orb_cols = [to_f32(pal.accent), to_f32(pal.cyan), to_f32(pal.accent2), to_f32(pal.orange), to_f32(pal.blue)];

        // Precompute orb screen positions once per frame.
        let mut orbs_px = [(0.0_f32, 0.0_f32, 1.0_f32, [0.0_f32; 3]); ORBS];
        let orb_count = self.orbs.len().min(ORBS);
        for (slot, o) in orbs_px.iter_mut().zip(&self.orbs) {
            let ox = o.x * wf;
            let oy = o.y * hf;
            let r = o.radius * min_dim;
            let rgb = orb_cols[usize::from(o.hue_idx).min(4)];
            *slot = (ox, oy, 1.0 / (r * r).max(1.0), rgb);
        }

        // 1. Render dreamy frosted-glass bokeh backdrop with Bayer micro-dithering.
        for y in 0..ch {
            let yf = y as f32;
            let yi = y as i32;
            let mut dy2 = [0.0_f32; ORBS];
            for (slot, &(_, oy, _, _)) in dy2.iter_mut().zip(&orbs_px[..orb_count]) {
                let dy = yf - oy;
                *slot = dy * dy;
            }
            for x in 0..cw {
                let xf = x as f32;
                let xi = x as i32;
                let mut sr = bg[0] * 1.9;
                let mut sg = bg[1] * 1.9;
                let mut sb = bg[2] * 1.9;
                let mut sw = 1.9_f32;

                for (&(ox, _, inv_r2, rgb), &orb_dy2) in orbs_px[..orb_count].iter().zip(&dy2[..orb_count]) {
                    let dx = xf - ox;
                    let d2 = (dx * dx + orb_dy2) * inv_r2;
                    if d2 < 2.2 {
                        // Soft bokeh disc with subtle luminous ring rim.
                        let disc = (1.0 - (d2 * 0.45).clamp(0.0, 1.0)).powi(2);
                        let rim = (-((d2 - 0.72).abs() * 3.8)).exp() * 0.32;
                        let weight = (disc + rim) * 0.85;
                        sr += rgb[0] * weight;
                        sg += rgb[1] * weight;
                        sb += rgb[2] * weight;
                        sw += weight;
                    }
                }

                let inv = 1.0 / sw;
                let quant = |val: f32| -> u8 {
                    let c = val.clamp(0.0, 255.0);
                    let base = c.floor();
                    let frac = ((c - base) * 16.0) as u8;
                    let out = if bayer_hit(xi, yi, frac) { base + 1.0 } else { base };
                    out.clamp(0.0, 255.0) as u8
                };
                canvas.set(xi, yi, pack(Rgb(quant(sr * inv), quant(sg * inv), quant(sb * inv))));
            }
        }

        // 2. Tiny evaporating micro-droplet trails.
        for m in &self.micros {
            if m.life < 0.08 {
                continue;
            }
            let px = (m.x * wf).round() as i32;
            let py = (m.y * hf).round() as i32;
            if let Some(bg_px) = canvas.get(px, py) {
                let col = mix_packed(pal.fg, bg_px, (m.life * 45.0) as u16);
                canvas.set(px, py, col);
            }
        }

        // 3. Refracting foreground water droplets with lower meniscus & specular highlight.
        for d in &self.drops {
            let cx = (d.x * wf).round() as i32;
            let cy = (d.y * hf).round() as i32;
            let r = ((d.r * min_dim).round() as i32).clamp(2, 10);
            let r2 = r * r;

            // Sample bokeh backdrop once before painting the droplet so refraction stays clean.
            let bg_top = canvas.get(cx, cy - r - 1).unwrap_or(pal.bg_deep);
            let bg_mid = canvas.get(cx, cy).unwrap_or(pal.bg_deep);
            let bg_bot = canvas.get(cx, cy + r + 1).unwrap_or(pal.bg_deep);

            for dy in -r..=r {
                for dx in -r..=r {
                    let dist2 = dx * dx + dy * dy;
                    if dist2 > r2 {
                        continue;
                    }
                    let px = cx + dx;
                    let py = cy + dy;
                    // Inverted optical lens refraction: upper half reflects bottom bokeh, lower reflects top.
                    let sample = if dy < 0 {
                        bg_bot
                    } else if dy > 0 {
                        bg_top
                    } else {
                        bg_mid
                    };
                    let edge = dist2 >= (r - 1) * (r - 1);
                    let col = if edge && dy > 0 {
                        // Subtle dark bottom shadow meniscus.
                        mix_packed(pal.bg_deep, sample, 55)
                    } else if edge && dy < 0 {
                        // Crisp bright upper glass rim.
                        mix_packed(pal.fg, sample, 60)
                    } else if dy > 0 {
                        // Caustic refracted glow pooled in the lower belly of the drop.
                        mix_packed(pal.fg, sample, 35)
                    } else {
                        mix_packed(pal.bg_deep, sample, 18)
                    };
                    canvas.set(px, py, col);
                }
            }

            // Sharp specular pinpoint on upper-left quadrant of the drop.
            canvas.set(cx - (r / 2).max(1), cy - (r / 2).max(1), pal.fg);
            if r >= 4 {
                canvas.set(cx - r / 2 + 1, cy - r / 2, pal.fg);
            }
        }
    }
}
