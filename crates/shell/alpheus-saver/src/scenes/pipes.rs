//! `pipes` — geometric 3D-shaded orthogonal pipes (`pipes.sh` reimagined in crisp pixel art).
//!
//! Multiple bevel-shaded 3-pixel-wide conduits weave across the screen with clean elbow joints,
//! specular highlights and soft dark drop shadows, gently clearing the canvas once density peaks
//! so the composition stays airy and balanced.

use super::{Rng, Scene, SceneKind};
use crate::render::canvas::Canvas;
use crate::render::palette::{Palette, mix_packed};

/// Logical pixels per pipe grid step (3 px shaded pipe + 3 px breathing room).
const STEP: i32 = 6;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Dir {
    Up,
    Down,
    Left,
    Right,
}

impl Dir {
    fn delta(self) -> (i32, i32) {
        match self {
            Dir::Up => (0, -1),
            Dir::Down => (0, 1),
            Dir::Left => (-1, 0),
            Dir::Right => (1, 0),
        }
    }

    fn turn_left(self) -> Self {
        match self {
            Dir::Up => Dir::Left,
            Dir::Left => Dir::Down,
            Dir::Down => Dir::Right,
            Dir::Right => Dir::Up,
        }
    }

    fn turn_right(self) -> Self {
        match self {
            Dir::Up => Dir::Right,
            Dir::Right => Dir::Down,
            Dir::Down => Dir::Left,
            Dir::Left => Dir::Up,
        }
    }
}

struct Walker {
    gx: i32,
    gy: i32,
    dir: Dir,
    hue: u8,
    straight_run: u8,
}

/// One painted segment on the pipe canvas.
#[derive(Clone, Copy)]
struct Seg {
    x0: i32,
    y0: i32,
    x1: i32,
    y1: i32,
    hue: u8,
    joint: bool,
}

#[derive(Default)]
pub struct Pipes {
    w: u16,
    h: u16,
    cols: i32,
    rows: i32,
    walkers: Vec<Walker>,
    segments: Vec<Seg>,
    max_segments: usize,
    rng: Option<Rng>,
    step_acc_ms: u32,
}

impl Pipes {
    fn rng_mut(&mut self) -> &mut Rng {
        self.rng.get_or_insert_with(|| Rng::new(91))
    }

    fn spawn_walker(rng: &mut Rng, cols: i32, rows: i32, hue: u8) -> Walker {
        let dir = match rng.range(4) {
            0 => Dir::Up,
            1 => Dir::Down,
            2 => Dir::Left,
            _ => Dir::Right,
        };
        Walker {
            gx: rng.range_i32(1, cols.saturating_sub(2).max(1)),
            gy: rng.range_i32(1, rows.saturating_sub(2).max(1)),
            dir,
            hue,
            straight_run: 0,
        }
    }

    fn step_walkers(&mut self) {
        let cols = self.cols;
        let rows = self.rows;
        if cols < 4 || rows < 4 {
            return;
        }
        let n = self.walkers.len();
        for i in 0..n {
            let Some(w) = self.walkers.get(i) else {
                continue;
            };
            let (gx, gy, mut dir, hue, straight) = (w.gx, w.gy, w.dir, w.hue, w.straight_run);
            let mut turned = false;
            if straight >= 2 && self.rng_mut().range(4) == 0 {
                dir = if self.rng_mut().range(2) == 0 { dir.turn_left() } else { dir.turn_right() };
                turned = true;
            }
            let (dx, dy) = dir.delta();
            let nx = gx + dx;
            let ny = gy + dy;

            if nx <= 0 || nx >= cols - 1 || ny <= 0 || ny >= rows - 1 {
                // Respawn cleanly at a fresh location with a new theme hue.
                let next_hue = (hue + 1) % 5;
                let fresh = Self::spawn_walker(self.rng_mut(), cols, rows, next_hue);
                if let Some(slot) = self.walkers.get_mut(i) {
                    *slot = fresh;
                }
                continue;
            }

            let seg = Seg { x0: gx * STEP, y0: gy * STEP, x1: nx * STEP, y1: ny * STEP, hue, joint: turned };
            self.segments.push(seg);
            if self.segments.len() > self.max_segments {
                let excess = self.segments.len() - self.max_segments;
                self.segments.drain(..excess);
            }
            if let Some(slot) = self.walkers.get_mut(i) {
                slot.gx = nx;
                slot.gy = ny;
                slot.dir = dir;
                slot.straight_run = if turned { 0 } else { straight.saturating_add(1) };
            }
        }
    }
}

impl Scene for Pipes {
    fn kind(&self) -> SceneKind {
        SceneKind::Pipes
    }

    fn resize(&mut self, w: u16, h: u16, seed: u64) {
        self.w = w.max(1);
        self.h = h.max(1);
        self.cols = (i32::from(self.w) / STEP).max(4);
        self.rows = (i32::from(self.h) / STEP).max(4);
        self.max_segments = ((self.cols * self.rows) as usize / 3).clamp(80, 420);
        self.step_acc_ms = 0;
        self.segments.clear();
        let mut rng = Rng::new(seed ^ 0x919E_0009);

        self.walkers.clear();
        for i in 0..5u8 {
            self.walkers.push(Self::spawn_walker(&mut rng, self.cols, self.rows, i));
        }
        self.rng = Some(rng);
        for _ in 0..18 {
            self.step_walkers();
        }
    }

    fn step(&mut self, dt_ms: u32) {
        self.step_acc_ms = self.step_acc_ms.saturating_add(dt_ms.min(200));
        while self.step_acc_ms >= 55 {
            self.step_acc_ms -= 55;
            self.step_walkers();
        }
    }

    fn draw(&self, canvas: &mut Canvas, pal: &Palette) {
        canvas.clear(pal.bg_deep);
        let hues = [pal.accent, pal.cyan, pal.accent2, pal.orange, pal.green];
        let total = self.segments.len().max(1);

        for (age_idx, seg) in self.segments.iter().enumerate() {
            // Smoothly fade the oldest 25% of segments back into `bg_deep` so the screen breathes.
            let fade_pct = if age_idx * 4 < total { (age_idx * 400 / total).clamp(15, 100) as u16 } else { 100 };
            let raw = hues[usize::from(seg.hue) % hues.len()];
            let body = mix_packed(raw, pal.bg_deep, fade_pct);
            let hi = mix_packed(pal.fg, body, if fade_pct > 70 { 42 } else { 20 });
            let shade = mix_packed(body, pal.bg_deep, 52);

            let x0 = seg.x0.min(seg.x1);
            let x1 = seg.x0.max(seg.x1);
            let y0 = seg.y0.min(seg.y1);
            let y1 = seg.y0.max(seg.y1);

            if y0 == y1 {
                // Horizontal 3-px bevelled pipe: top highlight, centre body, bottom shadow.
                let len = (x1 - x0 + 3).max(3);
                canvas.rect(x0 - 1, y0 - 1, len, 1, hi);
                canvas.rect(x0 - 1, y0, len, 1, body);
                canvas.rect(x0 - 1, y0 + 1, len, 1, shade);
            } else {
                // Vertical 3-px bevelled pipe: left highlight, centre body, right shadow.
                let len = (y1 - y0 + 3).max(3);
                canvas.rect(x0 - 1, y0 - 1, 1, len, hi);
                canvas.rect(x0, y0 - 1, 1, len, body);
                canvas.rect(x0 + 1, y0 - 1, 1, len, shade);
            }

            // Highlighted elbow rivet on turns.
            if seg.joint {
                canvas.set(seg.x0 - 1, seg.y0 - 1, pal.fg);
                canvas.set(seg.x0, seg.y0, hi);
            }
        }
    }
}
