//! `fliqlo` — timeless minimalist giant split-flap flip-clock inspired by Dieter Rams / Fliqlo.
//!
//! Renders bold custom modernist digits on two large rounded dark cards (`HH` and `MM`) divided
//! by a crisp mechanical split-flap hinge line, with a smooth top-to-bottom flap-fold animation
//! whenever a minute turns, a subtle seconds progress bar, and slow OLED anti-burn-in drift.

use alpheus_common::local_time::clock::{LocalTime, SHORT_DAYS, SHORT_MONTHS};

use super::{Scene, SceneKind};
use crate::render::canvas::Canvas;
use crate::render::font5x7::{draw_text, text_width};
use crate::render::palette::{Palette, mix_packed};

/// Custom bold 7×11 geometric modernist digits (much sleeker than 5×7 at giant flip-clock scale).
#[rustfmt::skip]
const BIG_DIGITS: [[u8; 11]; 10] = [
    // 0
    [0x3E, 0x7F, 0x63, 0x63, 0x63, 0x63, 0x63, 0x63, 0x63, 0x7F, 0x3E],
    // 1
    [0x0C, 0x1C, 0x3C, 0x0C, 0x0C, 0x0C, 0x0C, 0x0C, 0x0C, 0x3F, 0x3F],
    // 2
    [0x3E, 0x7F, 0x63, 0x03, 0x06, 0x1C, 0x38, 0x60, 0x60, 0x7F, 0x7F],
    // 3
    [0x3E, 0x7F, 0x63, 0x03, 0x1E, 0x1E, 0x03, 0x03, 0x63, 0x7F, 0x3E],
    // 4
    [0x06, 0x0E, 0x1E, 0x36, 0x66, 0x66, 0x7F, 0x7F, 0x06, 0x06, 0x06],
    // 5
    [0x7F, 0x7F, 0x60, 0x60, 0x7E, 0x7F, 0x03, 0x03, 0x63, 0x7F, 0x3E],
    // 6
    [0x3E, 0x7F, 0x60, 0x60, 0x7E, 0x7F, 0x63, 0x63, 0x63, 0x7F, 0x3E],
    // 7
    [0x7F, 0x7F, 0x03, 0x06, 0x0C, 0x0C, 0x18, 0x18, 0x18, 0x18, 0x18],
    // 8
    [0x3E, 0x7F, 0x63, 0x63, 0x3E, 0x3E, 0x63, 0x63, 0x63, 0x7F, 0x3E],
    // 9
    [0x3E, 0x7F, 0x63, 0x63, 0x63, 0x7F, 0x3F, 0x03, 0x03, 0x7F, 0x3E],
];

const FLIP_MS: u32 = 360;

#[derive(Default)]
pub struct Fliqlo {
    w: u16,
    h: u16,
    now: Option<LocalTime>,
    prev_min: u8,
    prev_hour: u8,
    flip_min_ms: u32,
    flip_hour_ms: u32,
}

impl Fliqlo {
    fn draw_rounded_card(canvas: &mut Canvas, (x, y, w, h): (i32, i32, i32, i32), top_col: u32, bot_col: u32, border: u32) {
        let mid_y = y + h / 2;
        // Main top & bottom flap halves with 2-px cut corners for crisp rounded aesthetic.
        canvas.rect(x + 2, y, w - 4, mid_y - y, top_col);
        canvas.rect(x + 1, y + 1, w - 2, mid_y - y - 1, top_col);
        canvas.rect(x, y + 2, w, mid_y - y - 2, top_col);

        canvas.rect(x, mid_y, w, h - (mid_y - y) - 2, bot_col);
        canvas.rect(x + 1, mid_y, w - 2, h - (mid_y - y) - 1, bot_col);
        canvas.rect(x + 2, mid_y, w - 4, h - (mid_y - y), bot_col);

        // Subtle top rim highlight.
        canvas.rect(x + 2, y, w - 4, 1, border);
    }

    #[expect(clippy::too_many_arguments, reason = "card geometry and digit pair for split-flap rendering")]
    fn draw_pair_clipped(canvas: &mut Canvas, x: i32, y: i32, scale: i32, d0: u8, d1: u8, color: u32, y_min: i32, y_max: i32) {
        let gap = scale * 2;
        let digit_w = 7 * scale;
        for (idx, digit) in [d0, d1].into_iter().enumerate() {
            let bits = BIG_DIGITS[usize::from(digit % 10)];
            let gx = x + (idx as i32) * (digit_w + gap);
            for (ry, row) in bits.iter().enumerate() {
                let py0 = y + (ry as i32) * scale;
                let py1 = py0 + scale;
                let cy0 = py0.max(y_min);
                let cy1 = py1.min(y_max);
                if cy0 >= cy1 {
                    continue;
                }
                for rx in 0..7 {
                    if (row >> (6 - rx)) & 1 != 0 {
                        canvas.rect(gx + rx * scale, cy0, scale, cy1 - cy0, color);
                    }
                }
            }
        }
    }

    #[expect(clippy::too_many_arguments, reason = "flip-card geometry, values and flip animation state")]
    fn draw_flip_card(
        canvas: &mut Canvas,
        pal: &Palette,
        x: i32,
        y: i32,
        card_w: i32,
        card_h: i32,
        scale: i32,
        cur: u8,
        prev: u8,
        flip_ms: u32,
    ) {
        let top_bg = mix_packed(pal.mid, pal.bg, 72);
        let bot_bg = mix_packed(pal.near, pal.bg_deep, 80);
        let rim = mix_packed(pal.raised, pal.fg_dim, 30);
        let digit_top = pal.fg;
        let digit_bot = mix_packed(pal.fg, pal.fg_dim, 84);

        Self::draw_rounded_card(canvas, (x, y, card_w, card_h), top_bg, bot_bg, rim);

        let pair_w = (7 * 2 + 2) * scale;
        let pair_h = 11 * scale;
        let dx = x + (card_w - pair_w) / 2;
        let dy = y + (card_h - pair_h) / 2;
        let mid_y = y + card_h / 2;

        if flip_ms == 0 {
            Self::draw_pair_clipped(canvas, dx, dy, scale, cur / 10, cur % 10, digit_top, y, mid_y);
            Self::draw_pair_clipped(canvas, dx, dy, scale, cur / 10, cur % 10, digit_bot, mid_y, y + card_h);
        } else {
            // Smooth mechanical flip: top half folds down (0..50%), bottom half unfolds (50..100%).
            let p = 1.0 - (flip_ms as f32 / FLIP_MS as f32).clamp(0.0, 1.0);
            // Static background reveals new top and old bottom.
            Self::draw_pair_clipped(canvas, dx, dy, scale, cur / 10, cur % 10, digit_top, y, mid_y);
            Self::draw_pair_clipped(canvas, dx, dy, scale, prev / 10, prev % 10, digit_bot, mid_y, y + card_h);
            let half_h = card_h / 2;
            if p < 0.5 {
                let fh = ((1.0 - p * 2.0) * half_h as f32) as i32;
                let fy = mid_y - fh;
                canvas.rect(x + 1, fy, card_w - 2, fh, mix_packed(top_bg, pal.bg_deep, 80));
                Self::draw_pair_clipped(canvas, dx, dy, scale, prev / 10, prev % 10, digit_top, fy, mid_y);
            } else {
                let fh = (((p - 0.5) * 2.0) * half_h as f32) as i32;
                canvas.rect(x + 1, mid_y, card_w - 2, fh, mix_packed(bot_bg, pal.fg, 8));
                Self::draw_pair_clipped(canvas, dx, dy, scale, cur / 10, cur % 10, digit_bot, mid_y, mid_y + fh);
            }
        }

        // Mechanical split-flap hinge line + subtle side pins.
        let hinge_h = (scale / 3).clamp(1, 3);
        canvas.rect(x, mid_y - hinge_h / 2, card_w, hinge_h, pal.bg_deep);
        canvas.rect(x + 2, mid_y - 2, 2, 4, pal.raised);
        canvas.rect(x + card_w - 4, mid_y - 2, 2, 4, pal.raised);
    }
}

impl Scene for Fliqlo {
    fn kind(&self) -> SceneKind {
        SceneKind::Fliqlo
    }

    fn resize(&mut self, w: u16, h: u16, _seed: u64) {
        self.w = w.max(1);
        self.h = h.max(1);
        let t = LocalTime::now().0;
        self.now = Some(t);
        self.prev_min = t.minute;
        self.prev_hour = t.hour;
        self.flip_min_ms = 0;
        self.flip_hour_ms = 0;
    }

    fn step(&mut self, dt_ms: u32) {
        let dt = dt_ms.min(200);
        let t = LocalTime::now().0;
        if let Some(prev) = self.now {
            if t.minute != prev.minute {
                self.prev_min = prev.minute;
                self.flip_min_ms = FLIP_MS;
            }
            if t.hour != prev.hour {
                self.prev_hour = prev.hour;
                self.flip_hour_ms = FLIP_MS;
            }
        }
        self.now = Some(t);
        self.flip_min_ms = self.flip_min_ms.saturating_sub(dt);
        self.flip_hour_ms = self.flip_hour_ms.saturating_sub(dt);
    }

    fn draw(&self, canvas: &mut Canvas, pal: &Palette) {
        let w = i32::from(self.w);
        let h = i32::from(self.h);
        canvas.clear(pal.bg_deep);
        let Some(t) = self.now else {
            return;
        };
        if w < 48 || h < 32 {
            return;
        }

        // Size cards boldly: ~48% of screen height, side by side with generous spacing.
        let scale = ((w / 46).min(h / 24)).clamp(1, 12);
        let pair_w = 16 * scale;
        let pair_h = 11 * scale;
        let card_w = pair_w + scale * 6;
        let card_h = pair_h + scale * 6;
        let gap = (scale * 3).max(6);
        let total_w = card_w * 2 + gap;

        // Gentle minute-based drift to protect OLED panels.
        let drift_x = ((i32::from(t.minute) % 5) - 2) * 2;
        let drift_y = (((i32::from(t.minute) / 5) % 3) - 1) * 2;
        let x0 = (w - total_w) / 2 + drift_x;
        let y0 = (h - card_h) / 2 - 4 + drift_y;

        Self::draw_flip_card(canvas, pal, x0, y0, card_w, card_h, scale, t.hour, self.prev_hour, self.flip_hour_ms);
        Self::draw_flip_card(canvas, pal, x0 + card_w + gap, y0, card_w, card_h, scale, t.minute, self.prev_min, self.flip_min_ms);

        // Minimalist seconds progress hairline + short date centred cleanly underneath.
        let bar_y = y0 + card_h + (scale * 2).max(6);
        if bar_y + 14 < h {
            let fill_w = (total_w * i32::from(t.second)) / 59;
            canvas.rect(x0, bar_y, total_w, 1, pal.mid);
            canvas.rect(x0, bar_y, fill_w.max(1), 1, pal.accent);

            let day_name = SHORT_DAYS.get(usize::from(t.weekday)).copied().unwrap_or("DAY");
            let mon_name = SHORT_MONTHS.get(usize::from(t.month.saturating_sub(1))).copied().unwrap_or("MON");
            let date_str = format!("{day_name}  {:02}  {mon_name}  {}", t.day, t.year);
            let date_scale = if scale >= 6 { 2 } else { 1 };
            let dw = text_width(&date_str, date_scale);
            if dw + 8 <= w {
                draw_text(canvas, (w - dw) / 2 + drift_x, bar_y + 6, &date_str, date_scale, pal.fg_dim);
            }
        }
    }
}
