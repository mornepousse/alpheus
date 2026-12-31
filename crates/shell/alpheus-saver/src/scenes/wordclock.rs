//! `wordclock` — minimalist Swiss typographic word clock inspired by QLOCKTWO.
//!
//! Displays a quiet etched 11×10 letter matrix where only the words telling the current local time
//! illuminate in `fg` and `accent`, with four corner minute dots for exact 1-minute precision and
//! a subtle vertical shimmer wave whenever the minute rolls over.

use alpheus_common::local_time::clock::LocalTime;

use super::{Scene, SceneKind};
use crate::render::canvas::{Canvas, bayer_hit};
use crate::render::font5x7::{GLYPH_H, GLYPH_W, glyph};
use crate::render::palette::{Palette, mix_packed};

const ROWS: usize = 10;
const COLS: usize = 11;

/// Classic 11×10 English word-clock matrix.
const MATRIX: [&[u8; COLS]; ROWS] = [
    b"ITLISASAMPM",
    b"ACQUARTERDC",
    b"TWENTYFIVEX",
    b"HALFSTENFTO",
    b"PASTERUNINE",
    b"ONESIXTHREE",
    b"FOURFIVETWO",
    b"EIGHTELEVEN",
    b"SEVENTWELVE",
    b"TENSEOCLOCK",
];

#[derive(Clone, Copy, PartialEq, Eq)]
enum CellGlow {
    Off,
    Accent,
    Primary,
}

#[derive(Default)]
pub struct Wordclock {
    w: u16,
    h: u16,
    last_minute: Option<u8>,
    wave_ms: u32,
    time_s: f32,
}

impl Wordclock {
    /// Lights a horizontal word span `(row, col_start..col_end)` in `grid`.
    fn light(grid: &mut [[CellGlow; COLS]; ROWS], row: usize, start: usize, end: usize, glow: CellGlow) {
        if let Some(r) = grid.get_mut(row)
            && let Some(span) = r.get_mut(start..end.min(COLS))
        {
            span.fill(glow);
        }
    }

    /// Computes active letter cells and exact `0..=4` corner minute dots for `(hour24, minute)`.
    fn layout_for_time(hour24: u8, minute: u8) -> ([[CellGlow; COLS]; ROWS], u8) {
        let mut grid = [[CellGlow::Off; COLS]; ROWS];
        let min = minute % 60;
        let bucket = min / 5; // 0..=11
        let rem = min % 5; // 0..=4 corner dots

        // Always light "IT IS" in accent.
        Self::light(&mut grid, 0, 0, 2, CellGlow::Accent);
        Self::light(&mut grid, 0, 3, 5, CellGlow::Accent);

        // Minutes phrase.
        match bucket {
            0 => Self::light(&mut grid, 9, 5, 11, CellGlow::Primary),      // OCLOCK
            1 | 11 => Self::light(&mut grid, 2, 6, 10, CellGlow::Primary), // FIVE
            2 | 10 => Self::light(&mut grid, 3, 5, 8, CellGlow::Primary),  // TEN
            3 | 9 => {
                Self::light(&mut grid, 1, 0, 1, CellGlow::Primary); // A
                Self::light(&mut grid, 1, 2, 9, CellGlow::Primary); // QUARTER
            }
            4 | 8 => Self::light(&mut grid, 2, 0, 6, CellGlow::Primary), // TWENTY
            5 | 7 => {
                Self::light(&mut grid, 2, 0, 6, CellGlow::Primary); // TWENTY
                Self::light(&mut grid, 2, 6, 10, CellGlow::Primary); // FIVE
            }
            6 => Self::light(&mut grid, 3, 0, 4, CellGlow::Primary), // HALF
            _ => {}
        }

        // Connector (`PAST` for :05..:30, `TO` for :35..:55).
        if (1..=6).contains(&bucket) {
            Self::light(&mut grid, 4, 0, 4, CellGlow::Accent); // PAST
        } else if bucket >= 7 {
            Self::light(&mut grid, 3, 9, 11, CellGlow::Accent); // TO
        }

        // Display hour (advances by 1 when using `TO`).
        let display_hour24 = if bucket >= 7 { (hour24 + 1) % 24 } else { hour24 % 24 };
        let hour12 = match display_hour24 % 12 {
            0 => 12,
            h => h,
        };
        match hour12 {
            1 => Self::light(&mut grid, 5, 0, 3, CellGlow::Primary),
            2 => Self::light(&mut grid, 6, 8, 11, CellGlow::Primary),
            3 => Self::light(&mut grid, 5, 6, 11, CellGlow::Primary),
            4 => Self::light(&mut grid, 6, 0, 4, CellGlow::Primary),
            5 => Self::light(&mut grid, 6, 4, 8, CellGlow::Primary),
            6 => Self::light(&mut grid, 5, 3, 6, CellGlow::Primary),
            7 => Self::light(&mut grid, 8, 0, 5, CellGlow::Primary),
            8 => Self::light(&mut grid, 7, 0, 5, CellGlow::Primary),
            9 => Self::light(&mut grid, 4, 7, 11, CellGlow::Primary),
            10 => Self::light(&mut grid, 9, 0, 3, CellGlow::Primary),
            11 => Self::light(&mut grid, 7, 5, 11, CellGlow::Primary),
            12 => Self::light(&mut grid, 8, 5, 11, CellGlow::Primary),
            _ => {}
        }

        // Subtle AM / PM indicator on row 0.
        if display_hour24 < 12 {
            Self::light(&mut grid, 0, 7, 9, CellGlow::Accent); // AM
        } else {
            Self::light(&mut grid, 0, 9, 11, CellGlow::Accent); // PM
        }

        (grid, rem)
    }

    fn draw_char(canvas: &mut Canvas, ch: char, x: i32, y: i32, scale: i32, col: u32) {
        let bits = glyph(ch);
        for (ry, &row) in bits.iter().enumerate() {
            for rx in 0..GLYPH_W {
                if (row >> (4 - rx)) & 1 != 0 {
                    canvas.rect(x + rx * scale, y + (ry as i32) * scale, scale, scale, col);
                }
            }
        }
    }
}

impl Scene for Wordclock {
    fn kind(&self) -> SceneKind {
        SceneKind::Wordclock
    }

    fn resize(&mut self, w: u16, h: u16, _seed: u64) {
        self.w = w.max(1);
        self.h = h.max(1);
        let t = LocalTime::now().0;
        self.last_minute = Some(t.minute);
        self.wave_ms = 900;
        self.time_s = 0.0;
    }

    fn step(&mut self, dt_ms: u32) {
        self.time_s += (dt_ms.min(200) as f32) * 0.001;
        let t = LocalTime::now().0;
        if self.last_minute != Some(t.minute) {
            self.last_minute = Some(t.minute);
            self.wave_ms = 1100;
        } else {
            self.wave_ms = self.wave_ms.saturating_sub(dt_ms);
        }
    }

    fn draw(&self, canvas: &mut Canvas, pal: &Palette) {
        let w = i32::from(canvas.width());
        let h = i32::from(canvas.height());
        canvas.clear(pal.bg_deep);
        if w < 80 || h < 64 {
            return;
        }

        let t = LocalTime::now().0;
        let (grid, rem) = Self::layout_for_time(t.hour, t.minute);

        // Choose crisp glyph scale and generous Swiss square-frame proportions.
        let min_dim = w.min(h);
        let scale = (min_dim / 145).clamp(1, 3);
        let cell_w = GLYPH_W * scale + scale * 4;
        let cell_h = GLYPH_H * scale + scale * 3;
        let matrix_w = (COLS as i32) * cell_w - scale * 4;
        let matrix_h = (ROWS as i32) * cell_h - scale * 3;
        let pad = (scale * 10).max(8);
        let box_w = (matrix_w + pad * 2).min(w - 4);
        let box_h = (matrix_h + pad * 2).min(h - 4);

        // Gentle 1-pixel-per-minute OLED burn-in drift within `±3` px.
        let drift_x = ((i32::from(t.minute) % 7) - 3).clamp(-3, 3);
        let drift_y = (((i32::from(t.minute) / 7) % 5) - 2).clamp(-2, 2);
        let bx = (w - box_w) / 2 + drift_x;
        let by = (h - box_h) / 2 + drift_y;

        // Subtle dark anodized bezel panel.
        let panel_bg = mix_packed(pal.bg, pal.bg_deep, 55);
        let border = mix_packed(pal.mid, pal.bg_deep, 72);
        canvas.rect(bx, by, box_w, box_h, panel_bg);
        canvas.rect(bx, by, box_w, 1, border);
        canvas.rect(bx, by + box_h - 1, box_w, 1, border);
        canvas.rect(bx, by, 1, box_h, border);
        canvas.rect(bx + box_w - 1, by, 1, box_h, border);

        // Letter colors.
        let etched = mix_packed(pal.mid, panel_bg, 68);
        let wave_hi = mix_packed(pal.accent2, panel_bg, 58);
        let primary_glow = mix_packed(pal.accent, panel_bg, 30);

        let wave_row = if self.wave_ms > 0 {
            let p = 1.0 - (self.wave_ms as f32) / 1100.0;
            Some(p * (ROWS as f32 + 1.0))
        } else {
            None
        };

        let ox = bx + (box_w - matrix_w) / 2;
        let oy = by + (box_h - matrix_h) / 2;

        // Pass 1: soft ambient glow behind active letters (before drawing glyphs so text stays crisp).
        for (r, row_cells) in grid.iter().enumerate() {
            let ly = oy + (r as i32) * cell_h;
            for (c, &cell) in row_cells.iter().enumerate() {
                if cell == CellGlow::Off {
                    continue;
                }
                let lx = ox + (c as i32) * cell_w;
                let cx = lx + (GLYPH_W * scale) / 2;
                let cy = ly + (GLYPH_H * scale) / 2;
                let (rad, dens) = if cell == CellGlow::Primary { (scale * 6, 7) } else { (scale * 5, 5) };
                canvas.dither_glow(cx, cy, rad, primary_glow, dens);
            }
        }

        // Pass 2: crisp etched and illuminated letter glyphs.
        for (r, row_bytes) in MATRIX.iter().enumerate() {
            let ly = oy + (r as i32) * cell_h;
            let wave_near = wave_row.is_some_and(|wr| ((r as f32) - wr).abs() < 1.1);
            for (c, &byte) in row_bytes.iter().enumerate() {
                let lx = ox + (c as i32) * cell_w;
                let ch = char::from(byte);
                let col = match grid[r][c] {
                    CellGlow::Off => {
                        if wave_near {
                            wave_hi
                        } else {
                            etched
                        }
                    }
                    CellGlow::Accent => pal.accent,
                    CellGlow::Primary => pal.fg,
                };
                Self::draw_char(canvas, ch, lx, ly, scale, col);
            }
        }

        // Four corner precision minute dots (`rem = 0..=4`), matching QLOCKTWO.
        let dot_inset = (pad / 2).max(4);
        let dot_r = scale.clamp(1, 2);
        let corners = [
            (bx + dot_inset, by + dot_inset),
            (bx + box_w - 1 - dot_inset, by + dot_inset),
            (bx + box_w - 1 - dot_inset, by + box_h - 1 - dot_inset),
            (bx + dot_inset, by + box_h - 1 - dot_inset),
        ];
        for (i, &(dx, dy)) in corners.iter().enumerate() {
            let lit = (i as u8) < rem;
            let col = if lit { pal.accent } else { etched };
            canvas.circle(dx, dy, dot_r, col);
        }

        // Minimal breathing seconds micro-bar tucked cleanly into the bottom border.
        let sec_w = ((box_w - 4) * i32::from(t.second)) / 59;
        let pulse = (0.72 + 0.28 * (self.time_s * 1.5).sin()) * 16.0;
        let bar_y = by + box_h - 1;
        for px in (bx + 2)..(bx + 2 + sec_w) {
            if bayer_hit(px, bar_y, pulse as u8) {
                canvas.set(px, bar_y, pal.accent);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn active_words(hour24: u8, minute: u8) -> String {
        let (grid, _) = Wordclock::layout_for_time(hour24, minute);
        let mut out = String::new();
        for (r, row) in grid.iter().enumerate() {
            let mut in_word = false;
            for (c, &cell) in row.iter().enumerate() {
                if cell != CellGlow::Off {
                    if !in_word && !out.is_empty() {
                        out.push(' ');
                    }
                    out.push(char::from(MATRIX[r][c]));
                    in_word = true;
                } else {
                    in_word = false;
                }
            }
        }
        out
    }

    #[test]
    fn decodes_key_times_and_minute_dots() {
        assert_eq!(active_words(0, 0), "IT IS AM TWELVE OCLOCK");
        assert_eq!(active_words(4, 15), "IT IS AM A QUARTER PAST FOUR");
        assert_eq!(active_words(9, 30), "IT IS AM HALF PAST NINE");
        assert_eq!(active_words(11, 45), "IT IS PM A QUARTER TO TWELVE");
        assert_eq!(active_words(15, 23), "IT IS PM TWENTY PAST THREE");
        assert_eq!(Wordclock::layout_for_time(15, 23).1, 3);
    }
}
