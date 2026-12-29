//! The rules' picker: the apps of the notification history, then `Other…`.

use crate::app::center::App;
use crate::app::center::tabs::settings::AppPicker;
use crate::ui::draw::{centered, clear, put, truncate};
use crate::ui::hit_map::HitMap;
use crate::ui::overlays::frame;
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::Style;

/// The most rows shown at once: the list scrolls with the cursor.
const ROWS_MAX: usize = 12;

/// The picker, a row per app and `Other…` last, the cursor's row selected.
pub fn app_picker(buf: &mut Buffer, area: Rect, app: &App, p: &AppPicker, hits: &mut HitMap) {
    let th = &app.theme;
    let labels = p.labels();
    let shown = labels.len().min(ROWS_MAX);
    let r = centered(area, area.width.saturating_sub(4).clamp(20, 44), shown as u16 + 4);
    let inner = frame(buf, r, " Rule for which app? ", app, hits);
    let first = p.at.saturating_sub(shown - 1);
    for (n, label) in labels.iter().skip(first).take(shown).enumerate() {
        let y = inner.y + n as u16;
        let style = if first + n == p.at { th.selected() } else { Style::default().fg(th.fg).bg(th.surface) };
        let row = Rect::new(inner.x, y, inner.width, 1);
        clear(buf, row, style);
        put(buf, row, inner.x + 1, y, &truncate(label, usize::from(inner.width.saturating_sub(2))), style);
    }
    let hint = "Enter picks · Esc cancels";
    put(buf, inner, inner.x + 1, inner.bottom().saturating_sub(1), hint, Style::default().fg(th.muted).bg(th.surface));
}
