//! What the tests draw with: a fixed time and a whole screen drawn on a `TestBackend`.

use super::hit_map::HitMap;
use super::render::render_at;
use crate::app::center::App;
use crate::views::home::local_time::LocalTime;
use ratatui::Terminal;
use ratatui::backend::TestBackend;
use ratatui::buffer::Buffer;

/// The fixed time the tests draw with: Sunday 15 November, 14:05.
pub const T: LocalTime = LocalTime { hour: 14, minute: 5, weekday: 0, day: 15, month: 10 };

/// Draws `app` on a w×h terminal at `T`; returns the rows and the regions.
pub fn draw(app: &App, w: u16, h: u16) -> (Vec<String>, HitMap) {
    draw_at(app, w, h, Some(T))
}

/// Draws `app` on a w×h terminal at `now`; returns the rows and the regions.
pub fn draw_at(app: &App, w: u16, h: u16, now: Option<LocalTime>) -> (Vec<String>, HitMap) {
    let mut t = Terminal::new(TestBackend::new(w, h)).unwrap();
    let mut hits = HitMap::default();
    t.draw(|f| hits = render_at(f, app, now)).unwrap();
    let buf = t.backend().buffer();
    let rows = (0..h).map(|y| (0..w).map(|x| buf[(x, y)].symbol()).collect::<String>()).collect();
    (rows, hits)
}

/// The cells `render_at` leaves on a w×h terminal.
pub fn buffer_at(app: &App, w: u16, h: u16, now: Option<LocalTime>) -> Buffer {
    let mut t = Terminal::new(TestBackend::new(w, h)).unwrap();
    t.draw(|f| {
        render_at(f, app, now);
    })
    .unwrap();
    t.backend().buffer().clone()
}
