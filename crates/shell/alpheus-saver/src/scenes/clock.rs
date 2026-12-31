//! Optional pixel-art `--clock` overlay and `--preview` hint banner.

use alpheus_common::local_time::clock::{LocalTime, SHORT_DAYS, SHORT_MONTHS};

use crate::render::canvas::Canvas;
use crate::render::font5x7::{GLYPH_H, draw_text, draw_text_outlined, text_width};
use crate::render::palette::Palette;
use crate::scenes::SceneKind;

/// Draws a sleek framed pixel-art clock badge (`HH:MM` + short date) in the bottom-right corner,
/// with subtle minute-based OLED anti-burn-in drift.
pub fn draw_clock(canvas: &mut Canvas, pal: &Palette, time: LocalTime) {
    let w = i32::from(canvas.width());
    let h = i32::from(canvas.height());
    let clock_str = format!("{:02}:{:02}", time.hour, time.minute);
    let day_name = SHORT_DAYS.get(usize::from(time.weekday)).copied().unwrap_or("DAY");
    let mon_name = SHORT_MONTHS.get(usize::from(time.month.saturating_sub(1))).copied().unwrap_or("MON");
    let date_str = format!("{day_name} {:02} {mon_name}", time.day);

    let scale = if w >= 260 && h >= 140 { 2 } else { 1 };
    let tw = text_width(&clock_str, scale);
    let dw = text_width(&date_str, 1);
    let inner_w = tw.max(dw);
    let pad_x = 6;
    let pad_y = 4;
    let box_w = inner_w + pad_x * 2;
    let box_h = GLYPH_H * scale + 3 + GLYPH_H + pad_y * 2;
    let margin = 8;
    if w < box_w + margin * 2 || h < box_h + margin * 2 {
        return;
    }

    // Gentle 8-pixel orbit that shifts once a minute to prevent static pixels on OLED panels.
    let drift_x = ((i32::from(time.minute) % 5) - 2) * 2;
    let drift_y = (((i32::from(time.minute) / 5) % 4) - 2) * 2;
    let bx = (w - box_w - margin - 4 + drift_x).clamp(margin, w - box_w - margin);
    let by = (h - box_h - margin - 4 + drift_y).clamp(margin, h - box_h - margin);

    canvas.rect(bx, by, box_w, box_h, pal.bg_deep);
    canvas.rect(bx, by, box_w, 1, pal.accent);
    canvas.rect(bx, by + box_h - 1, box_w, 1, pal.mid);
    canvas.rect(bx, by, 1, box_h, pal.mid);
    canvas.rect(bx + box_w - 1, by, 1, box_h, pal.mid);

    let tx = bx + (box_w - tw) / 2;
    let ty = by + pad_y;
    draw_text_outlined(canvas, tx, ty, &clock_str, scale, pal.fg, pal.bg);
    let dx = bx + (box_w - dw) / 2;
    let dy = ty + GLYPH_H * scale + 3;
    draw_text(canvas, dx, dy, &date_str, 1, pal.fg_dim);
}

/// Draws the brief bottom scene banner in `--preview` mode.
pub fn draw_preview_banner(canvas: &mut Canvas, pal: &Palette, kind: SceneKind, pixel_size: u32, clock: bool) {
    let w = i32::from(canvas.width());
    let h = i32::from(canvas.height());
    let clk = if clock { "ON" } else { "OFF" };
    let text = format!("< {} >  PX:{pixel_size}  CLK:{clk}  ESC:QUIT", kind.label());
    let tw = text_width(&text, 1);
    let pad_x = 6;
    let pad_y = 4;
    let box_w = tw + pad_x * 2;
    let box_h = GLYPH_H + pad_y * 2;
    if w < box_w + 6 || h < box_h + 6 {
        return;
    }
    let bx = (w - box_w) / 2;
    let by = h - box_h - 8;
    canvas.rect(bx, by, box_w, box_h, pal.bg_deep);
    canvas.rect(bx, by, box_w, 1, pal.accent);
    canvas.rect(bx, by + box_h - 1, box_w, 1, pal.mid);
    canvas.rect(bx, by, 1, box_h, pal.mid);
    canvas.rect(bx + box_w - 1, by, 1, box_h, pal.mid);
    draw_text_outlined(canvas, bx + pad_x, by + pad_y, &text, 1, pal.fg, pal.bg);
}

#[cfg(test)]
mod tests {
    use super::*;
    use alpheus_common::theme::roles::Roles;

    #[test]
    fn clock_and_preview_banner_draw_without_panicking_at_any_size() {
        let pal = Palette::from_roles(&Roles::default());
        let t = LocalTime { year: 2026, month: 12, day: 31, weekday: 4, hour: 10, minute: 30, second: 0 };
        for &(w, h) in &[(1, 1), (40, 20), (320, 180), (480, 270)] {
            let mut c = Canvas::new(w, h);
            draw_clock(&mut c, &pal, t);
            draw_preview_banner(&mut c, &pal, SceneKind::Topo, 3, true);
        }
    }
}
