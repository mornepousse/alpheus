//! The body of a tab, drawn as rows: one focusable item per row, headings and lists around it.
//!
//! `render` sends the Theme and Diagnostics tabs, and Home when it fits as a dashboard, to their own
//! drawing; every other tab is a list of `Row`s that its `views/<tab>` builds (`rows`) and that
//! this file scrolls so that the focused row stays visible and draws (`draw_item`). An item is
//! drawn in the classic way (a `▶` marker, brackets) or in the rail way (`controls.rs`: a band
//! under the focus, gauges, switches, chips), and every region it makes clickable goes into the
//! `HitMap`.
//!
//! Never:
//! - change the `App`;
//! - write outside the body it was given (`draw::put` clips).
//!
//! See: docs/features/control-center.md.

use super::controls::Brush;
use super::draw::{put, truncate};
use super::hit::Target;
use super::hit_map::HitMap;
use super::ink::{self, Ink};
use super::rail::tab_hue;
use super::render::Chrome;
use crate::app::center::App;
use crate::look::shape::Shape;
use crate::look::theme::Theme;
use crate::state::intent::command::profile_label;
use crate::state::item::Item;
use crate::state::item::slider_id::SliderId;
use crate::state::item::toggle_id::{ToggleId, toggle_label};
use crate::state::loadable::Loadable;
use crate::state::tab::Tab;
use crate::views::appearance;
use crate::views::bluetooth;
use crate::views::diagnostics;
use crate::views::displays;
use crate::views::displays::map::MapCell;
use crate::views::home;
use crate::views::home::local_time::LocalTime;
use crate::views::network;
use crate::views::power;
use crate::views::settings;
use crate::views::sound;
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::{Color, Modifier, Style};

/// Maximum width of a slider bar, in cells.
const BAR_W: u16 = 24;

/// One line of a tab's body.
pub(crate) enum Row {
    Blank,
    Heading(&'static str),
    Text(String),
    Error(String),
    Item(usize),
    /// Row of the display map.
    Map(usize),
}

/// Where an item's row is drawn.
pub(crate) struct Line {
    /// The row's line on screen.
    pub(crate) y: u16,
    /// The item on it.
    pub(crate) i: usize,
    /// Cells of the label column; 0 for a row that places its own values.
    pub(crate) label_w: u16,
}

/// One item's row as it is drawn: the body's cells, the line and the item on it, and the hits it
/// leaves. The tabs' own `draw_*` write through it.
pub(crate) struct ItemRow<'a> {
    buf: &'a mut Buffer,
    body: Rect,
    y: u16,
    i: usize,
    app: &'a App,
    hits: &'a mut HitMap,
    rail: bool,
    /// Cells of the label column.
    label_w: u16,
}

impl<'a> ItemRow<'a> {
    /// The row of one item of `body`.
    pub(crate) fn new(buf: &'a mut Buffer, body: Rect, app: &'a App, hits: &'a mut HitMap, chrome: Chrome, line: Line) -> Self {
        let Line { y, i, label_w } = line;
        ItemRow { buf, body, y, i, app, hits, rail: chrome == Chrome::Rail, label_w }
    }

    pub(crate) fn app(&self) -> &'a App {
        self.app
    }

    pub(crate) fn body(&self) -> Rect {
        self.body
    }

    pub(crate) fn y(&self) -> u16 {
        self.y
    }

    pub(crate) fn i(&self) -> usize {
        self.i
    }

    pub(crate) fn rail(&self) -> bool {
        self.rail
    }

    pub(crate) fn focused(&self) -> bool {
        self.i == self.app.focus
    }

    /// Where the row's text starts.
    pub(crate) fn lx(&self) -> u16 {
        self.body.x + 2
    }

    /// Where the state starts, after the label column.
    pub(crate) fn vx(&self) -> u16 {
        self.lx() + self.label_w
    }

    /// The row's whole line.
    pub(crate) fn rect(&self) -> Rect {
        Rect::new(self.body.x, self.y, self.body.width, 1)
    }

    /// What the row sits on: the focused row's band under the rail, unless the shape draws no fill.
    pub(crate) fn under(&self) -> Color {
        let th = &self.app.theme;
        if self.rail && self.focused() && th.shape != Shape::Line { th.selection } else { th.bg }
    }

    /// The name of a thing on the row: accent and bold under the classic focus; under the rail the
    /// band carries the focus, so `fg` on it (the accent does not read on every `selection`).
    pub(crate) fn name_style(&self) -> Style {
        let th = &self.app.theme;
        if self.focused() && !self.rail { Style::default().fg(th.accent).add_modifier(Modifier::BOLD) } else { Style::default().fg(th.fg) }
    }

    /// A setting's label.
    pub(crate) fn label_style(&self) -> Style {
        let th = &self.app.theme;
        match (self.rail, self.focused()) {
            (false, true) => Style::default().fg(th.accent).add_modifier(Modifier::BOLD),
            (true, true) if th.shape == Shape::Line => {
                Style::default().fg(tab_hue(th, self.app.tab)).add_modifier(Modifier::BOLD | Modifier::UNDERLINED)
            }
            (true, true) => Style::default().fg(th.fg).add_modifier(Modifier::BOLD),
            _ => Style::default().fg(th.fg),
        }
    }

    /// The cells, for a control that paints more than a run of text.
    pub(crate) fn cells(&mut self) -> &mut Buffer {
        self.buf
    }

    /// The rail's controls, in the tab's hue.
    pub(crate) fn brush(&mut self) -> Brush<'_> {
        let th = &self.app.theme;
        Brush::new(self.buf, self.body, th, tab_hue(th, self.app.tab))
    }

    /// Writes `text` on the row from column `x`; returns the cells it took.
    pub(crate) fn put(&mut self, x: u16, text: &str, style: Style) -> u16 {
        put(self.buf, self.body, x, self.y, text, style)
    }

    pub(crate) fn hit(&mut self, r: Rect, target: Target) {
        self.hits.push(r, target);
    }

    /// Makes the whole line a click on the item.
    pub(crate) fn hit_row(&mut self) {
        self.hit(self.rect(), Target::Item(self.i));
    }
}

/// Draws the shown tab into `body` and records its clickable regions.
pub fn render(buf: &mut Buffer, body: Rect, app: &App, hits: &mut HitMap, chrome: Chrome, now: Option<LocalTime>) {
    if app.tab == Tab::Appearance {
        return appearance::render(buf, body, app, hits);
    }
    if app.tab == Tab::Diagnostics {
        return diagnostics::render(buf, body, app, hits, chrome, now);
    }
    if app.tab == Tab::Settings {
        return settings::render(buf, body, app, hits, chrome);
    }
    // Home as a dashboard beside the rail when its body has room (the classic chrome keeps the rows).
    if app.tab == Tab::Home && chrome == Chrome::Rail && home::fits(body) {
        return home::render(buf, body, app, hits, now);
    }
    let map: Vec<Vec<MapCell>> = if app.tab == Tab::Displays {
        let focused = displays::focused_output(app);
        displays::map::map_canvas(app.outputs(), focused.as_deref(), body.width.saturating_sub(4))
    } else {
        Vec::new()
    };
    let rail = chrome == Chrome::Rail;
    let hue = tab_hue(&app.theme, app.tab);
    let rows = rows(app, map.len(), rail);
    let label_w = app.tab.spec().label_width;
    // The rows scroll up just enough to show the focused item; with no focused item they stay on top.
    let focus_row = rows.iter().position(|r| matches!(r, Row::Item(i) if *i == app.focus)).unwrap_or(0);
    let h = usize::from(body.height);
    let offset = if focus_row >= h { focus_row + 1 - h } else { 0 };
    let items = app.items();
    for (n, row) in rows.iter().skip(offset).take(h).enumerate() {
        let y = body.y + n as u16;
        let th = &app.theme;
        match row {
            Row::Blank => {}
            Row::Heading(t) if rail => Brush::new(buf, body, th, hue).heading(body.x, y, t),
            Row::Heading(t) => {
                put(buf, body, body.x, y, t, Style::default().fg(th.muted).add_modifier(Modifier::BOLD));
            }
            Row::Text(t) => {
                put(buf, body, body.x + 2, y, t, Style::default().fg(th.fg));
            }
            Row::Error(e) => {
                put(buf, body, body.x + 2, y, &format!("✗ {e}"), Style::default().fg(th.error));
            }
            Row::Item(i) => {
                if let Some(item) = items.get(*i) {
                    let mut row = ItemRow::new(buf, body, app, hits, chrome, Line { y, i: *i, label_w });
                    draw_item(&mut row, item);
                }
            }
            Row::Map(k) => {
                if let Some(line) = map.get(*k) {
                    displays::map::draw_map_row(buf, body, body.x + 2, y, line, app);
                }
            }
        }
    }
}

/// Rows of the tab; `map_rows`: height of the display map.
fn rows(app: &App, map_rows: usize, rail: bool) -> Vec<Row> {
    let mut rows = Vec::new();
    if app.search.editing || !app.search.text.is_empty() {
        let cursor = if app.search.editing { "▏" } else { "" };
        rows.push(Row::Text(format!("Search: {}{cursor}", app.search.text)));
        rows.push(Row::Blank);
    }
    let items = app.items();
    match app.tab {
        Tab::Power => power::rows(app, &items, &mut rows),
        Tab::Home => {
            for i in 0..items.len() {
                if i > 0 {
                    rows.push(Row::Blank);
                }
                rows.push(Row::Item(i));
            }
        }
        Tab::Sound => sound::rows(app, &items, &mut rows),
        Tab::Network => network::rows(app, rail, &mut rows),
        Tab::Appearance | Tab::Diagnostics | Tab::Settings => {}
        Tab::Displays => displays::rows(app, map_rows, &mut rows),
        Tab::Bluetooth => bluetooth::rows(app, &mut rows),
    }
    rows
}

/// Draws one item on its row, and records its regions (the row, a slider's bar, a chip). The
/// kinds of item that belong to a tab's own file are drawn by that file.
fn draw_item(row: &mut ItemRow<'_>, item: &Item) {
    let app = row.app();
    let th = &app.theme;
    let (focused, body, y) = (row.focused(), row.body(), row.y());
    if row.rail() {
        if focused {
            let line = row.rect();
            ink::band(row.cells(), line, th.selection, tab_hue(th, app.tab), th.bg, th.shape);
        }
    } else {
        row.put(body.x, if focused { "▶" } else { " " }, Style::default().fg(th.accent));
    }
    match item {
        Item::Slider(id) => slider_row(row, *id),
        Item::Toggle(ToggleId::Airplane) if app.airplane_hard_blocked() => network::draw_hard_blocked(row),
        Item::Toggle(id) => toggle_row(row, *id),
        Item::Profile => {
            row.put(row.lx(), "Power profile", row.label_style());
            row.hit_row();
            draw_profile_value(row);
        }
        Item::DisplayProfiles => displays::draw_profiles(row),
        Item::Output(name) => displays::output::draw_output(row, name),
        Item::ShieldDevice(id) => network::shield::draw_device(row, *id),
        Item::BtDevice(mac) => bluetooth::draw_device(row, mac),
        Item::NightLight => displays::draw_night(row),
        Item::Diag(_) | Item::Setting(_) => {} // drawn by `diagnostics` and `settings`, which have their own rows
        Item::Vpn(_) | Item::Wifi(_) | Item::WifiMore | Item::WifiShare | Item::WifiLogin => network::draw_row(row, item),
        Item::Button(c) => {
            let lx = row.lx();
            let w = if row.rail() {
                row.brush().button(lx, y, c, focused)
            } else {
                let style = if focused { th.filled() } else { Style::default().fg(th.accent) };
                row.put(lx, &format!("[ {} ]", c.label()), style)
            };
            // Clickable area intentionally limited to the drawn button (not the whole row).
            row.hit(Rect::new(body.x, y, w + 2, 1), Target::Item(row.i()));
        }
    }
}

/// A slider's row: its label, then the gauge (Rail) or the bar; the row and the bar are clickable.
fn slider_row(row: &mut ItemRow<'_>, id: SliderId) {
    let app = row.app();
    let label_max = usize::from(row.label_w.saturating_sub(1));
    row.put(row.lx(), &truncate(&app.slider_label(id), label_max), row.label_style());
    row.hit_row();
    let (v, muted) = (app.slider_loadable(id), app.slider_muted(id));
    let (body, vx, y) = (row.body(), row.vx(), row.y());
    let bar = if row.rail() { row.brush().gauge(vx, y, &v, muted) } else { draw_slider(row.cells(), body, vx, y, &v, muted, &app.theme) };
    if let Some(bar) = bar {
        row.hit(bar, Target::Slider { item: row.i() });
    }
}

/// A switch's row: its label, then the switch (Rail) or the toggle; the whole row is clickable.
fn toggle_row(row: &mut ItemRow<'_>, id: ToggleId) {
    let app = row.app();
    row.put(row.lx(), toggle_label(id), row.label_style());
    row.hit_row();
    let (body, vx, y) = (row.body(), row.vx(), row.y());
    if row.rail() {
        row.brush().switch(vx, y, &app.toggle_loadable(id));
    } else {
        draw_toggle(row.cells(), body, vx, y, &app.toggle_loadable(id), &app.theme);
    }
}

/// The values of the "Power profile" row: `…` while loading, the error, or one chip per profile
/// (the active one filled), each clickable.
fn draw_profile_value(row: &mut ItemRow<'_>) {
    let app = row.app();
    let th = &app.theme;
    let (body, vx, y) = (row.body(), row.vx(), row.y());
    // Chips on the focused row's band sit on its colour.
    let (hue, line, behind) = (tab_hue(th, app.tab), th.shape == Shape::Line, row.under());
    match &app.data.profiles {
        Loadable::Loading => {
            row.put(vx, "…", Style::default().fg(th.muted));
        }
        Loadable::Failed(e) => {
            row.put(vx, &format!("✗ {e}"), Style::default().fg(th.error));
        }
        Loadable::Ready(p) => {
            let mut x = vx;
            for (j, name) in p.available.iter().enumerate() {
                let active = *name == p.active;
                let text = format!(" {} ", profile_label(name));
                let w = if row.rail() {
                    let (fg, fill) = if active { (th.on_accent, hue) } else { (th.ink(th.muted, th.raised, 3.0), th.raised) };
                    let fill = if line && !active { th.muted } else { fill };
                    ink::chip(row.cells(), body, x, y, &text, Ink { fg, fill, behind, bold: active }, th.shape)
                } else {
                    let style = if active { th.filled() } else { Style::default().fg(th.muted) };
                    row.put(x, &text, style)
                };
                row.hit(Rect::new(x, y, w, 1), Target::ProfileOption(j));
                x = x.saturating_add(w + 1);
            }
        }
    }
}

/// The classic slider: a bar of `█` and `░`, then the value and `muted`. Returns the bar's rectangle
/// for the click, or None when there is no bar to click (loading, failed, or no room).
fn draw_slider(buf: &mut Buffer, clip: Rect, x: u16, y: u16, v: &Loadable<u8>, muted: bool, th: &Theme) -> Option<Rect> {
    match v {
        Loadable::Loading => {
            put(buf, clip, x, y, "…", Style::default().fg(th.muted));
            None
        }
        Loadable::Failed(e) => {
            put(buf, clip, x, y, &format!("✗ {e}"), Style::default().fg(th.error));
            None
        }
        Loadable::Ready(p) => {
            // 12 columns reserved for "100 % muted".
            let w = BAR_W.min(clip.right().saturating_sub(x).saturating_sub(12));
            if w < 3 {
                put(buf, clip, x, y, &format!("{p} %"), Style::default().fg(th.fg));
                return None;
            }
            let filled = (u32::from((*p).min(100)) * u32::from(w) + 50) / 100;
            let bar: String = (0..w).map(|k| if u32::from(k) < filled { '█' } else { '░' }).collect();
            put(buf, clip, x, y, &bar, Style::default().fg(th.accent));
            let mut tail = format!(" {p:>3} %");
            if muted {
                tail.push_str(" muted");
            }
            put(buf, clip, x + w, y, &tail, Style::default().fg(th.fg));
            Some(Rect::new(x, y, w, 1))
        }
    }
}

/// The classic toggle: `[■] on` or `[ ] off`, or `…` while loading and the error when failed.
fn draw_toggle(buf: &mut Buffer, clip: Rect, x: u16, y: u16, v: &Loadable<bool>, th: &Theme) {
    let (text, style) = match v {
        Loadable::Loading => ("…".to_string(), Style::default().fg(th.muted)),
        Loadable::Failed(e) => (format!("✗ {e}"), Style::default().fg(th.error)),
        Loadable::Ready(true) => ("[■] on".to_string(), Style::default().fg(th.accent)),
        Loadable::Ready(false) => ("[ ] off".to_string(), Style::default().fg(th.muted)),
    };
    put(buf, clip, x, y, &text, style);
}
