//! The control center's drawing: `render` draws the whole screen from an `App` and returns the map
//! of clickable regions.
//!
//! Two layouts share the work. The classic one (a terminal smaller than `rail::RAIL_MIN_W` by
//! `rail::RAIL_MIN_H`) has the tab bar on top, the tab in the middle, then the status line and the
//! shortcut bar at the foot; the rail one (`rail/mod.rs`) has a left rail of tabs, a header with a live
//! summary and, on the last row, the same shortcuts drawn as keycaps. The tab's body is drawn by
//! `tabs.rs` (and the tab's own `ui/<tab>.rs`), the overlays last (`overlays.rs`) so that their
//! regions win a click. Below `MIN_W` by `MIN_H` only a message is drawn.
//!
//! Never:
//! - change the `App`: it is read-only here, so a draw can happen any number of times;
//! - write outside the area it was given: plain text goes through `draw::put`, which clips; frames
//!   are ratatui `Block`s rendered inside their rectangle (`overlays.rs`, `home.rs`), and
//!   `controls.rs` recolours one cell after its own clip check;
//! - panic on a small window (`small_sizes_never_panic`, `overlays_never_panic_in_a_small_window`).
//!
//! See: docs/features/control-center.md,
//! docs/decisions.md ("The control center draws its rail from 84 by 26 cells, and its dashboard from 64 by 20").

mod appearance;
mod bluetooth;
mod controls;
mod diagnostics;
mod digits;
mod displays;
pub mod draw;
pub mod hit;
pub mod home;
mod journal;
mod network;
mod overlays;
mod power;
pub mod rail;
mod report_views;
mod settings;
pub mod shape;
mod sound;
mod tabs;

pub use hit::{HitMap, Target};

use crate::app::App;
use crate::state::intent::action::Action;
use crate::state::tab::Tab;
use draw::put;
use home::LocalTime;
use ratatui::Frame;
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::{Modifier, Style};

/// Below this size only a message is shown (never a panic). The width and the height are checked
/// together: either one too small is enough.
pub const MIN_W: u16 = 30;
pub const MIN_H: u16 = 8;
/// "alpheus" and the two spaces after it, in the tab bar.
const BRAND_W: usize = 9;

/// Which chrome a terminal of this size gets.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Chrome {
    /// The tab bar on top, the status line and the shortcut bar at the foot.
    Classic,
    /// The left rail (see `rail`).
    Rail,
}

/// The rail chrome needs both its minimum width and its minimum height; otherwise the classic one.
pub fn chrome(area: Rect) -> Chrome {
    if area.width >= rail::RAIL_MIN_W && area.height >= rail::RAIL_MIN_H { Chrome::Rail } else { Chrome::Classic }
}

/// Draws everything at the local time now (see `render_at`).
pub fn render(f: &mut Frame, app: &App) -> HitMap {
    render_at(f, app, LocalTime::now())
}

/// Draws everything; `now` is the time Home's dashboard shows (none: no clock).
pub fn render_at(f: &mut Frame, app: &App, now: Option<LocalTime>) -> HitMap {
    let area = f.area();
    let buf = f.buffer_mut();
    let mut hits = HitMap::default();
    let th = &app.theme;
    draw::clear(buf, area, Style::default().fg(th.fg).bg(th.bg));
    if area.width < MIN_W || area.height < MIN_H {
        put(buf, area, area.x, area.y, "alpheus: window too small", Style::default().fg(th.error));
        return hits;
    }
    if chrome(area) == Chrome::Rail {
        let body = rail::render(buf, area, app, &mut hits);
        tabs::render(buf, body, app, &mut hits, Chrome::Rail, now);
    } else {
        let bar = |y| Rect::new(area.x, y, area.width, 1);
        let body = Rect::new(area.x + 1, area.y + 2, area.width - 2, area.height - 4);
        tab_bar(buf, bar(area.y), app, &mut hits);
        tabs::render(buf, body, app, &mut hits, Chrome::Classic, now);
        status_line(buf, bar(area.bottom() - 2), app);
        shortcut_bar(buf, bar(area.bottom() - 1), app);
    }
    overlays::render(buf, area, app, &mut hits);
    hits
}

/// The classic layout's tab bar: the brand when there is room, then one label per tab (`1 Home`),
/// each a click target.
fn tab_bar(buf: &mut Buffer, r: Rect, app: &App, hits: &mut HitMap) {
    let th = &app.theme;
    let mut x = r.x + 1;
    // Each label carries its own spaces, so the tabs sit glued together; when the padded labels do
    // not fit (nine tabs in 80 columns) the trailing space of each goes and one space is left between.
    let width = |labels: &[String]| labels.iter().map(|l| l.chars().count()).sum::<usize>();
    let build = |short: bool, pad: &str| -> Vec<String> {
        Tab::ALL
            .iter()
            .enumerate()
            .map(|(i, t)| {
                format!(" {} {}{pad}", crate::state::tab_spec::digit(i).unwrap_or("·"), if short { t.short_title() } else { t.title() })
            })
            .collect()
    };
    // The full titles first; the nine of them are wider than a narrow terminal, whose bar then takes the
    // short ones (`BT`, `Diag`, `Theme`).
    let mut labels = build(false, " ");
    for (short, pad) in [(false, ""), (true, " "), (true, "")] {
        if width(&labels) < usize::from(r.width) {
            break;
        }
        labels = build(short, pad);
    }
    // The brand ("alpheus" and two spaces) goes first when the nine tabs would not fit beside it.
    let tabs_w = width(&labels);
    if tabs_w + BRAND_W < usize::from(r.width) {
        x += put(buf, r, x, r.y, "alpheus", Style::default().fg(th.accent).add_modifier(Modifier::BOLD)) + 2;
    }
    for (t, label) in Tab::ALL.iter().zip(&labels) {
        let style = if *t == app.tab { th.selected() } else { Style::default().fg(th.fg) };
        let w = put(buf, r, x, r.y, label, style);
        hits.push(Rect::new(x, r.y, w, 1), Target::Tab(*t));
        // Glued together: each label already carries its own spaces.
        x = x.saturating_add(w);
    }
}

/// The classic layout's status line: the tab's name and the last message, then the last action's
/// error and the startup warning in the error colour.
fn status_line(buf: &mut Buffer, r: Rect, app: &App) {
    let th = &app.theme;
    let style = Style::default().fg(th.fg).bg(th.surface);
    draw::clear(buf, r, style);
    let last = app.status.last.as_deref().unwrap_or("ready");
    let mut x = r.x + 1;
    x += put(buf, r, x, r.y, &format!("{} · {last}", app.tab.title()), style);
    // Last action error, then the startup warning (persistent).
    for msg in [&app.status.error, &app.status.warning].into_iter().flatten() {
        x = x.saturating_add(put(buf, r, x, r.y, &format!(" · ✗ {msg}"), Style::default().fg(th.error).bg(th.surface)));
    }
}

/// The keys to name at the foot of the screen, as (key, what it does): the shown tab's own first,
/// then the generic ones. The classic layout draws them on the shortcut bar, the rail layout as
/// keycaps; both take this list. While the search box is being edited the list is just
/// Enter (Confirm) and Esc (Clear).
pub(crate) fn shortcut_pairs(app: &App) -> Vec<(String, &'static str)> {
    let km = &app.keymap;
    let mut pairs: Vec<(String, &'static str)> = Vec::new();
    if app.search.editing {
        pairs.push(("Enter".into(), "Confirm"));
        pairs.push(("Esc".into(), "Clear"));
    } else {
        let adjust = format!("{}/{}", km.label(Action::Decrease), km.label(Action::Increase));
        match app.tab {
            Tab::Home => home::hints(&mut pairs, km, adjust),
            Tab::Sound => sound::hints(&mut pairs, km, adjust),
            Tab::Network => network::hints(&mut pairs, km),
            Tab::Bluetooth => bluetooth::hints(&mut pairs, app, km),
            Tab::Power => power::hints(&mut pairs, km),
            Tab::Diagnostics => diagnostics::hints(&mut pairs, app, km),
            Tab::Appearance => appearance::hints(&mut pairs, app, km),
            Tab::Displays => displays::hints(&mut pairs, app, km),
            Tab::Settings => settings::hints(&mut pairs, app, km),
        }
        // Generic keys last: a bar too narrow for every pair drops Back, then Palette, then Help
        // then Quit before any key that acts on the focused item.
        pairs.push((km.label(Action::Quit), "Quit"));
        pairs.push((km.label(Action::Help), "Help"));
        pairs.push((km.label(Action::Palette), "Palette"));
        pairs.push((km.label(Action::Back), "Back"));
    }
    pairs
}

/// The classic layout's shortcut bar: the pairs in order, stopping before the first one that does
/// not fit whole.
fn shortcut_bar(buf: &mut Buffer, r: Rect, app: &App) {
    let th = &app.theme;
    let mut x = r.x + 1;
    for (key, what) in shortcut_pairs(app) {
        if key.is_empty() {
            continue; // action with no key (unassigned in config.toml)
        }
        // Width of the "key label" pair, without the trailing padding: if it
        // doesn't fit whole before the right edge, stop rather than cut a
        // label in the middle of a word.
        let w = key.chars().count() as u16 + 1 + what.chars().count() as u16;
        if x.saturating_add(w) > r.right() {
            break;
        }
        x = x.saturating_add(put(buf, r, x, r.y, &key, Style::default().fg(th.accent).add_modifier(Modifier::BOLD)));
        x = x.saturating_add(put(buf, r, x, r.y, &format!(" {what}  "), Style::default().fg(th.fg)));
    }
}

#[cfg(test)]
pub(crate) mod testing {
    use super::*;
    use ratatui::Terminal;
    use ratatui::backend::TestBackend;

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
}

#[cfg(test)]
mod contrast_tests;
#[cfg(test)]
mod tests;
