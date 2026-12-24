//! The dashboard's clock: block digits, the date, the greeting and the summary.

use crate::app::center::App;
use crate::ui::digits::big_glyph;
use crate::ui::draw::{put, truncate};
use crate::views::home::local_time::{DAYS, LocalTime, MONTHS};
use crate::views::home::{greeting, summary, width};
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::{Modifier, Style};

/// Columns the time takes in big digits at `scale`, with the cell after each glyph.
fn clock_width(scale: u16) -> u16 {
    4 * (3 * scale + 1) + scale + 1
}

/// The clock strip: the time in big digits, the date, the greeting and the summary beside it, a rule
/// under it. With no time, the summary alone.
pub(in crate::views) fn clock(buf: &mut Buffer, r: Rect, app: &App, now: Option<LocalTime>) {
    let th = &app.theme;
    // The digits' first row: a margin above them when the strip has 5 rows.
    let top = r.y + r.height.saturating_sub(4);
    let sum = summary(app);
    let bold = Style::default().fg(th.fg).add_modifier(Modifier::BOLD);
    let quiet = Style::default().fg(th.muted);
    // A thin rule under the strip, accent on its left third.
    let ry = r.bottom().saturating_sub(1);
    for k in 0..r.width {
        let c = if k < r.width / 3 { th.accent } else { th.raised };
        put(buf, r, r.x + k, ry, "─", Style::default().fg(c));
    }
    let Some(t) = now else {
        put(buf, r, r.x + 1, top + 1, &truncate(&sum, usize::from(r.width.saturating_sub(2))), quiet);
        return;
    };
    let day = DAYS[usize::from(t.weekday % 7)];
    let date = format!("{} {}", t.day, MONTHS[usize::from(t.month % 12)]);
    let hello = greeting(t.hour);
    // The first arrangement that fits: the date beside the digits and the greeting right-aligned, or
    // all three stacked beside them; two-cell pixels before one-cell ones.
    let (dw, hw, sw) = (width(day).max(width(&date)), width(hello), width(&sum));
    let mut scale = 1;
    let mut side = false;
    for (try_scale, try_side) in [(2, true), (1, true), (2, false)] {
        let dx = r.x + 1 + clock_width(try_scale) + 2;
        let need = if try_side { dw + 2 + hw.max(sw) + 1 } else { (width(day) + 1 + width(&date)).max(hw).max(sw) + 1 };
        if dx + need <= r.right() {
            scale = try_scale;
            side = try_side;
            break;
        }
    }
    let mut x = r.x + 1;
    for ch in format!("{:02}:{:02}", t.hour, t.minute).chars() {
        x += big_glyph(buf, r, x, top, ch, scale, Style::default().fg(th.accent)) + 1;
    }
    let dx = x + 2;
    if side {
        put(buf, r, dx, top, day, bold);
        put(buf, r, dx, top + 1, &date, quiet);
        let right = |w: u16| r.right().saturating_sub(w + 1).max(dx + dw + 2);
        put(buf, r, right(hw), top, hello, bold);
        put(buf, r, right(sw), top + 1, &sum, quiet);
    } else {
        let w = put(buf, r, dx, top, day, bold);
        put(buf, r, dx + w + 1, top, &date, quiet);
        put(buf, r, dx, top + 1, hello, bold);
        put(buf, r, dx, top + 2, &truncate(&sum, usize::from(r.right().saturating_sub(dx + 1))), quiet);
    }
}
