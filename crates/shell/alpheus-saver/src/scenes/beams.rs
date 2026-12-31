//! `beams` — authentic Omarchy / `TerminalTextEffects`-style kinetic typography on pure `bg_deep`.
//!
//! Renders either a bold geometric wordmark (`ALPHEUS` or `--text <TEXT>`) or custom multi-line
//! ASCII/block art from `$XDG_CONFIG_HOME/alpheus/saver.txt`, cycling smoothly through four
//! kinetic effects:
//! 1. **Beams**: horizontal & vertical laser beams sweep across the screen, lighting the banner.
//! 2. **Decrypt**: blocks flicker through cipher shapes before locking into place with a flash.
//! 3. **Blackhole**: every block spirals into a central singularity, flashes, and bursts back.
//! 4. **Rain**: blocks cascade smoothly from the top edge and settle into crisp formation.

use super::{Rng, Scene, SceneKind};
use crate::banner::Banner;
use crate::render::canvas::Canvas;
use crate::render::font5x7::{GLYPH_H, GLYPH_W, glyph, text_width};
use crate::render::palette::{Palette, mix_packed};

/// Duration of one full effect cycle in milliseconds (8 seconds).
const CYCLE_MS: u32 = 8000;
const EFFECT_COUNT: u8 = 4;

struct Cell {
    tx: f32,
    ty: f32,
    order: f32,
    angle: f32,
    radius: f32,
    glyph_seed: u32,
}

#[derive(Default)]
pub struct Beams {
    w: u16,
    h: u16,
    banner: Banner,
    scale: i32,
    cells: Vec<Cell>,
    time_ms: u32,
    effect_idx: u8,
}

impl Beams {
    pub fn new(banner: Banner) -> Self {
        Beams { banner, ..Beams::default() }
    }

    fn build_banner(&mut self, seed: u64) {
        let w = i32::from(self.w);
        let h = i32::from(self.h);
        let mut rng = Rng::new(seed ^ 0xB3A4_0005);
        let cx = w as f32 * 0.5;
        let cy = h as f32 * 0.5;
        self.cells.clear();

        let mut push_cell = |px: i32, py: i32| {
            let tx = px as f32;
            let ty = py as f32;
            let dx = tx - cx;
            let dy = ty - cy;
            let radius = (dx * dx + dy * dy).sqrt();
            let angle = dy.atan2(dx);
            let order = (rng.range(1000) as f32) * 0.001;
            self.cells.push(Cell { tx, ty, order, angle, radius, glyph_seed: rng.next_u32() });
        };

        match &self.banner {
            Banner::Word(word) => {
                let raw_w = text_width(word, 1).max(1);
                let scale_w = (w * 64 / 100) / raw_w;
                let scale_h = (h * 34 / 100) / GLYPH_H;
                self.scale = scale_w.min(scale_h).clamp(1, 9);
                let logo_w = text_width(word, self.scale);
                let logo_h = GLYPH_H * self.scale;
                let lx = (w - logo_w) / 2;
                let ly = (h - logo_h) / 2;
                let step = (GLYPH_W + 1) * self.scale;
                for (ci, ch) in word.chars().enumerate() {
                    let bits = glyph(ch);
                    let gx = lx + (ci as i32) * step;
                    for (ry, row) in bits.iter().enumerate() {
                        for rx in 0..GLYPH_W {
                            if (row >> (4 - rx)) & 1 != 0 {
                                push_cell(gx + rx * self.scale, ly + (ry as i32) * self.scale);
                            }
                        }
                    }
                }
            }
            Banner::Art { width, height, cells } => {
                let scale_w = (w * 70 / 100) / (*width).max(1);
                let scale_h = (h * 60 / 100) / (*height).max(1);
                self.scale = scale_w.min(scale_h).clamp(1, 8);
                let art_w = width * self.scale;
                let art_h = height * self.scale;
                let ox = (w - art_w) / 2;
                let oy = (h - art_h) / 2;
                for &(ax, ay) in cells {
                    push_cell(ox + ax * self.scale, oy + ay * self.scale);
                }
            }
        }
    }

    fn draw_beams(&self, canvas: &mut Canvas, pal: &Palette, progress: f32) {
        let w = i32::from(self.w);
        let h = i32::from(self.h);
        let s = self.scale;
        let dim = mix_packed(pal.mid, pal.bg_deep, 55);
        let beam_glow = mix_packed(pal.cyan, pal.bg_deep, 35);

        let hx = ((progress / 0.55).clamp(0.0, 1.0) * (w as f32 + 40.0) - 20.0) as i32;
        let vy = (((progress - 0.30) / 0.55).clamp(0.0, 1.0) * (h as f32 + 30.0) - 15.0) as i32;

        if progress < 0.58 {
            canvas.rect(hx - 2, 0, 5, h, beam_glow);
            canvas.rect(hx, 0, 1, h, pal.cyan);
        }
        if (0.30..0.88).contains(&progress) {
            canvas.rect(0, vy - 1, w, 3, beam_glow);
            canvas.rect(0, vy, w, 1, pal.accent);
        }

        for c in &self.cells {
            let cx = c.tx as i32;
            let cy = c.ty as i32;
            let dist_h = (cx - hx).abs();
            let dist_v = (cy - vy).abs();
            let hit_h = progress < 0.58 && dist_h < s * 4;
            let hit_v = (0.30..0.88).contains(&progress) && dist_v < s * 3;
            let revealed = (cx <= hx) || (progress >= 0.30 && cy <= vy);

            let col = if (hit_h && dist_h < s) || (hit_v && dist_v < s) {
                pal.fg
            } else if hit_h {
                pal.cyan
            } else if hit_v {
                pal.accent
            } else if revealed {
                if progress > 0.88 {
                    let fade = (((1.0 - progress) / 0.12) * 100.0) as u16;
                    mix_packed(pal.fg, dim, fade)
                } else {
                    mix_packed(pal.fg, pal.accent, 25)
                }
            } else {
                dim
            };
            canvas.rect(cx, cy, s, s, col);
        }
    }

    fn draw_decrypt(&self, canvas: &mut Canvas, pal: &Palette, progress: f32) {
        let s = self.scale;
        let tick = self.time_ms / 55;
        let scramble_dim = mix_packed(pal.accent2, pal.bg_deep, 55);

        for c in &self.cells {
            let cx = c.tx as i32;
            let cy = c.ty as i32;
            let lock_t = 0.15 + c.order * 0.55;
            if progress < lock_t {
                let hash = c.glyph_seed.wrapping_add(tick.wrapping_mul(31));
                let phase = hash & 7;
                if phase < 2 {
                    canvas.rect(cx, cy, s, s, scramble_dim);
                } else if phase == 2 {
                    canvas.rect(cx, cy, s, (s / 2).max(1), pal.cyan);
                } else if phase == 3 {
                    canvas.rect(cx, cy + s / 2, s, (s / 2).max(1), pal.accent2);
                } else {
                    canvas.rect(cx + s / 3, cy + s / 3, (s / 2).max(1), (s / 2).max(1), pal.fg_dim);
                }
            } else if progress < lock_t + 0.06 {
                canvas.rect(cx, cy, s, s, pal.fg);
            } else if progress < lock_t + 0.14 {
                canvas.rect(cx, cy, s, s, pal.accent);
            } else {
                canvas.rect(cx, cy, s, s, mix_packed(pal.fg, pal.accent, 20));
            }
        }
    }

    fn draw_blackhole(&self, canvas: &mut Canvas, pal: &Palette, progress: f32) {
        let w = i32::from(self.w);
        let h = i32::from(self.h);
        let cx = w as f32 * 0.5;
        let cy = h as f32 * 0.5;
        let s = self.scale;

        let pull = if progress < 0.42 {
            let u = progress / 0.42;
            u * u
        } else if progress < 0.52 {
            1.0
        } else if progress < 0.85 {
            let u = (progress - 0.52) / 0.33;
            let inv = 1.0 - u;
            inv * inv * inv
        } else {
            0.0
        };

        if pull > 0.25 {
            let ring_r = ((1.05 - pull) * 26.0 + 4.0) as i32;
            canvas.dither_glow(w / 2, h / 2, ring_r + 8, pal.accent2, 6);
            canvas.ring(w / 2, h / 2, ring_r, pal.accent);
            if pull > 0.85 {
                canvas.circle(w / 2, h / 2, 3, pal.fg);
            }
        }

        for c in &self.cells {
            let spin = pull * (3.6 + c.order * 2.2);
            let r = c.radius * (1.0 - pull * 0.94);
            let a = c.angle + spin;
            let px = (cx + a.cos() * r) as i32;
            let py = (cy + a.sin() * r) as i32;

            let col = if pull > 0.72 {
                pal.fg
            } else if pull > 0.30 {
                if c.order > 0.5 { pal.accent } else { pal.cyan }
            } else if pull > 0.02 {
                pal.accent2
            } else {
                mix_packed(pal.fg, pal.accent, 22)
            };
            canvas.rect(px, py, s, s, col);
        }
    }

    fn draw_rain(&self, canvas: &mut Canvas, pal: &Palette, progress: f32) {
        let s = self.scale;
        let trail_col = mix_packed(pal.cyan, pal.bg_deep, 42);
        for c in &self.cells {
            let start = c.order * 0.42;
            let dur = 0.36;
            if progress < start {
                continue;
            }
            let u = ((progress - start) / dur).clamp(0.0, 1.0);
            // Smooth cubic ease-out as blocks drop into their target slot.
            let inv = 1.0 - u;
            let ease = 1.0 - inv * inv * inv;
            let start_y = -(s as f32 * 2.0);
            let py = (start_y + (c.ty - start_y) * ease) as i32;
            let px = c.tx as i32;
            if u < 1.0 {
                // Falling comet tail above the dropping block.
                canvas.rect(px, py - s * 2, s, s * 2, trail_col);
                canvas.rect(px, py, s, s, pal.cyan);
            } else if progress < start + dur + 0.08 {
                canvas.rect(px, py, s, s, pal.fg);
            } else {
                canvas.rect(px, py, s, s, mix_packed(pal.fg, pal.accent, 22));
            }
        }
    }
}

impl Scene for Beams {
    fn kind(&self) -> SceneKind {
        SceneKind::Beams
    }

    fn resize(&mut self, w: u16, h: u16, seed: u64) {
        self.w = w.max(1);
        self.h = h.max(1);
        self.time_ms = 0;
        self.effect_idx = 0;
        self.build_banner(seed);
    }

    fn step(&mut self, dt_ms: u32) {
        self.time_ms = self.time_ms.saturating_add(dt_ms.min(200));
        if self.time_ms >= CYCLE_MS {
            self.time_ms %= CYCLE_MS;
            self.effect_idx = (self.effect_idx + 1) % EFFECT_COUNT;
        }
    }

    fn draw(&self, canvas: &mut Canvas, pal: &Palette) {
        canvas.clear(pal.bg_deep);
        let progress = (self.time_ms as f32 / CYCLE_MS as f32).clamp(0.0, 1.0);
        match self.effect_idx {
            0 => self.draw_beams(canvas, pal, progress),
            1 => self.draw_decrypt(canvas, pal, progress),
            2 => self.draw_blackhole(canvas, pal, progress),
            _ => self.draw_rain(canvas, pal, progress),
        }
    }
}
