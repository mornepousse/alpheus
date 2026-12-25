//! The Settings tab's drawing: a page rail, then the page's rows with their values and hints.
//! The rail is a row of chips when the body is narrow; each row shows its value, where the value comes from, and under the list the hint of the selected
//! row. The boxes it opens (text, Show as TOML, the restart question) are drawn here too.
//!
//! Never:
//! - change the state: everything here reads the `App`;
//! - draw anything for a tab without the daemon but the daemon's own line.
//!
//! See: docs/features/settings.md, docs/features/control-center.md (Settings).

mod picker;

pub use picker::app_picker;

use crate::app::center::App;
use crate::app::center::tabs::report_views::wrap_rows;
use crate::app::center::tabs::settings::setting_item::SettingItem;
use crate::app::center::tabs::settings::{RowView, TextEdit, TomlView, page_noun};
use crate::input::keymap::Keymap;
use crate::state::intent::action::Action;
use crate::state::item::Item;
use crate::state::loadable::Loadable;
use crate::state::tab::Tab;
use crate::ui::draw::{centered, put, truncate};
use crate::ui::hit::Target;
use crate::ui::hit_map::HitMap;
use crate::ui::ink;
use crate::ui::overlays::frame;
use crate::ui::rail::tab_hue;
use crate::ui::render::Chrome;
use alpheus_common::settings::keys::key;
use alpheus_common::settings::keys::page::Page;
use alpheus_common::settings::keys::widget::Widget;
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::{Modifier, Style};

/// A body this wide has the page rail on its left; a narrower one has a row of chips on top.
const SUBRAIL_MIN_W: u16 = 80;
/// The page rail's width, and the gap after it.
const SUBRAIL_W: u16 = 16;
/// Cells of a slider's bar.
const BAR: u16 = 10;

/// Draws the tab into `body` and records its clickable rows.
pub fn render(buf: &mut Buffer, body: Rect, app: &App, hits: &mut HitMap, chrome: Chrome) {
    let th = &app.theme;
    match &app.settings.body {
        Loadable::Loading => {
            put(buf, body, body.x + 2, body.y, "…", Style::default().fg(th.muted));
        }
        Loadable::Failed(e) => {
            // The daemon's own sentence, wrapped: the older-daemon one is longer than the body.
            for (n, line) in wrap_words(&format!("✗ {e}"), usize::from(body.width.saturating_sub(2))).iter().enumerate() {
                put(buf, body, body.x + 2, body.y + n as u16, line, Style::default().fg(th.error));
            }
        }
        Loadable::Ready(_) => ready(buf, body, app, hits, chrome),
    }
}

fn ready(buf: &mut Buffer, body: Rect, app: &App, hits: &mut HitMap, chrome: Chrome) {
    let list = if body.width >= SUBRAIL_MIN_W {
        sub_rail(buf, body, app, hits, chrome);
        Rect::new(body.x + SUBRAIL_W + 2, body.y, body.width - SUBRAIL_W - 2, body.height)
    } else {
        chips(buf, body, app, hits, chrome);
        Rect::new(body.x, body.y + 2, body.width, body.height.saturating_sub(2))
    };
    // The last row is the selected row's hint, the one above it stays blank.
    let rows = Rect::new(list.x, list.y, list.width, list.height.saturating_sub(2));
    let items = app.items();
    let h = usize::from(rows.height);
    let offset = if app.focus >= h { app.focus + 1 - h } else { 0 };
    for (n, item) in items.iter().enumerate().skip(offset).take(h) {
        let Item::Setting(s) = item else { continue };
        item_row(buf, rows, rows.y + (n - offset) as u16, n, s, app, hits, chrome);
    }
    let hint = hint_of(app, items.get(app.focus));
    put(
        buf,
        list,
        list.x + 2,
        list.bottom().saturating_sub(1),
        &truncate(&hint, usize::from(list.width.saturating_sub(2))),
        Style::default().fg(app.theme.muted),
    );
}

/// The pages in a column at the body's left; the current one marked.
fn sub_rail(buf: &mut Buffer, body: Rect, app: &App, hits: &mut HitMap, chrome: Chrome) {
    let th = &app.theme;
    for (i, page) in Page::LISTED.iter().enumerate() {
        let y = body.y + i as u16;
        let row = Rect::new(body.x, y, SUBRAIL_W, 1);
        let on = *page == app.settings.page;
        if on && chrome == Chrome::Rail {
            ink::band(buf, row, th.selection, tab_hue(th, Tab::Settings), th.bg, th.shape);
        }
        let style = if on { Style::default().fg(th.fg).add_modifier(Modifier::BOLD) } else { Style::default().fg(th.muted) };
        put(buf, row, body.x + 1, y, &format!("{} {}", if on { "▸" } else { " " }, page.title()), style);
        hits.push(row, Target::SettingsPage(*page));
    }
}

/// The pages as chips on the first row.
fn chips(buf: &mut Buffer, body: Rect, app: &App, hits: &mut HitMap, chrome: Chrome) {
    let th = &app.theme;
    let mut x = body.x + 1;
    for page in Page::LISTED {
        let on = page == app.settings.page;
        let style = match (on, chrome) {
            (true, _) => th.filled(),
            (false, _) => Style::default().fg(th.muted),
        };
        let w = put(buf, body, x, body.y, &format!(" {} ", page.title()), style);
        hits.push(Rect::new(x, body.y, w, 1), Target::SettingsPage(page));
        x = x.saturating_add(w + 1);
    }
}

/// The row view a key's row shows.
fn view<'a>(app: &'a App, path: &str) -> Option<&'a RowView> {
    app.settings.rows.iter().find(|r| r.key.path == path)
}

/// One item on row `y`.
#[expect(clippy::too_many_arguments, reason = "a ratatui draw: the buffer, the place, the state and the hit map")]
fn item_row(buf: &mut Buffer, area: Rect, y: u16, i: usize, item: &SettingItem, app: &App, hits: &mut HitMap, chrome: Chrome) {
    let th = &app.theme;
    let focused = i == app.focus;
    let row = Rect::new(area.x, y, area.width, 1);
    if chrome == Chrome::Rail {
        if focused {
            ink::band(buf, row, th.selection, tab_hue(th, Tab::Settings), th.bg, th.shape);
        }
    } else {
        put(buf, area, area.x, y, if focused { "▶" } else { " " }, Style::default().fg(th.accent));
    }
    let fg = Style::default().fg(th.fg);
    let muted = Style::default().fg(th.muted);
    let label = if focused { fg.add_modifier(Modifier::BOLD) } else { fg };
    let lx = area.x + 2;
    let vx = lx + area.width.saturating_sub(4).min(30).min(area.width * 5 / 8);
    hits.push(row, Target::Item(i));
    match item {
        SettingItem::Row(path) => {
            let Some(v) = view(app, path) else { return };
            let (l, m) = if v.dim.is_some() { (muted, muted) } else { (label, fg) };
            put(buf, area, lx, y, &truncate(v.key.label, usize::from(vx - lx).saturating_sub(1)), l);
            // The tag is whole or absent: the value is cut to leave it room. A dim row says
            // `inactive`; its reason is the hint, which has the whole line.
            let tag = if v.dim.is_some() { "inactive" } else { v.tag.unwrap_or("") };
            let room = u16::try_from(tag.chars().count() + 2).unwrap_or(0);
            let used = value(buf, Rect { width: area.width.saturating_sub(room), ..area }, vx, y, v, m, app);
            put(buf, area, vx + used + 2, y, tag, muted);
        }
        SettingItem::Entry(path, at) => entry(buf, area, (lx + 2, y), path, *at, app, label),
        SettingItem::Add(path) => {
            let full = key(path).is_some_and(|k| match k.widget {
                Widget::Strings { max_items, .. } => {
                    app.settings.raw(path).is_some_and(|r| crate::app::center::tabs::settings::list_len(r) >= max_items)
                }
                Widget::Rules => app
                    .settings
                    .raw(path)
                    .is_some_and(|r| crate::app::center::tabs::settings::rule_count(r) >= crate::app::center::tabs::settings::RULES_MAX),
                _ => false,
            });
            let label = if matches!(key(path).map(|k| k.widget), Some(Widget::Rules)) { "Add a rule…" } else { "Add…" };
            put(buf, area, lx + 2, y, label, if full { muted } else { Style::default().fg(th.accent) });
        }
        SettingItem::ResetPage => {
            put(buf, area, lx, y, "[ Reset this page ]", if focused { th.filled() } else { Style::default().fg(th.accent) });
        }
        SettingItem::ShowToml => show_toml(buf, area, (lx, y), app, focused),
    }
}

/// The value of a row, drawn by its widget; returns the cells it took.
fn value(buf: &mut Buffer, area: Rect, x: u16, y: u16, v: &RowView, style: Style, app: &App) -> u16 {
    let th = &app.theme;
    match v.key.widget {
        Widget::Switch => {
            let on = v.value == "on";
            put(
                buf,
                area,
                x,
                y,
                if on { "[■] on" } else { "[ ] off" },
                if on { Style::default().fg(th.accent) } else { Style::default().fg(th.muted) },
            )
        }
        Widget::Slider { min, max, .. } => {
            let at = v.value.parse::<f64>().unwrap_or(min);
            let n = (((at - min) / (max - min)).clamp(0.0, 1.0) * f64::from(BAR)).round() as u16;
            let bar: String = (0..BAR).map(|k| if k < n { '█' } else { '░' }).collect();
            let w = put(buf, area, x, y, &bar, Style::default().fg(th.accent));
            w + 1 + put(buf, area, x + w + 1, y, &v.value, style)
        }
        Widget::Chooser(_) => put(buf, area, x, y, &format!("‹ {} ›", v.value), style),
        Widget::Words { .. } | Widget::Strings { .. } | Widget::Rules | Widget::NightLight => {
            let open = app.settings.open == Some(v.key.path);
            put(buf, area, x, y, &format!("{} {}", if open { "▾" } else { "▸" }, v.value), style)
        }
        _ => put(buf, area, x, y, &truncate(&v.value, usize::from(area.right().saturating_sub(x))), style),
    }
}

/// An entry of the open list: a word with its switch, or a string.
fn entry(buf: &mut Buffer, area: Rect, (x, y): (u16, u16), path: &str, at: usize, app: &App, label: Style) {
    let th = &app.theme;
    let Some(k) = key(path) else { return };
    let Some(e) = app.settings.entry(path, at) else { return };
    if e.divider {
        put(buf, area, x, y, &format!("── {} ──", e.text), Style::default().fg(th.muted));
        return;
    }
    let mark = match k.widget {
        Widget::Words { .. } if e.on => "[■] ",
        Widget::Words { .. } => "[ ] ",
        _ => "",
    };
    let off = matches!(k.widget, Widget::Words { .. }) && !e.on;
    let style = if off || app.settings.entry_dim(path, &e.text).is_some() { Style::default().fg(th.muted) } else { label };
    put(buf, area, x, y, &format!("{mark}{}", e.text), style);
}

/// `[ Show as TOML ]`, dim and saying why when the page has nothing saved.
fn show_toml(buf: &mut Buffer, area: Rect, (x, y): (u16, u16), app: &App, focused: bool) {
    let th = &app.theme;
    if app.settings.saved_on_page() {
        put(buf, area, x, y, "[ Show as TOML ]", if focused { th.filled() } else { Style::default().fg(th.accent) });
    } else {
        let w = put(buf, area, x, y, "[ Show as TOML ]", Style::default().fg(th.muted));
        put(buf, area, x + w + 2, y, "nothing saved on this page", Style::default().fg(th.muted));
    }
}

/// The line under the list: what the selected item is or what Reset does.
fn hint_of(app: &App, item: Option<&Item>) -> String {
    let Some(Item::Setting(s)) = item else { return String::new() };
    match s {
        SettingItem::Entry(p, _) if *p == crate::app::center::tabs::settings::RULES_KEY => {
            crate::app::center::tabs::settings::RULES_HINT.to_string()
        }
        SettingItem::Entry(p, at) if entry_why(app, p, *at).is_some() => entry_why(app, p, *at).unwrap_or_default().to_string(),
        SettingItem::Row(p) | SettingItem::Entry(p, _) | SettingItem::Add(p) => {
            let Some(v) = view(app, p) else { return String::new() };
            if let Some(why) = v.dim {
                return why.to_string();
            }
            v.hint.clone()
        }
        SettingItem::ResetPage => format!("Resets every saved value of {} page", page_noun(app.settings.page)),
        SettingItem::ShowToml => "The saved lines of this page, to copy into your configuration".into(),
    }
}

/// Why the `at`th entry of `path`'s list is not live, when it is not.
fn entry_why(app: &App, path: &str, at: usize) -> Option<&'static str> {
    app.settings.entry_dim(path, &app.settings.entry(path, at)?.text)
}

/// `text` cut into rows of at most `width` cells at its spaces (a word longer than a row is cut).
fn wrap_words(text: &str, width: usize) -> Vec<String> {
    let mut rows: Vec<String> = Vec::new();
    for word in text.split_whitespace() {
        match rows.last_mut() {
            Some(row) if row.chars().count() + 1 + word.chars().count() <= width => {
                row.push(' ');
                row.push_str(word);
            }
            _ => rows.extend(wrap_rows(word, width)),
        }
    }
    rows
}

/// The text box.
pub fn text_box(buf: &mut Buffer, area: Rect, app: &App, t: &TextEdit, hits: &mut HitMap) {
    let th = &app.theme;
    let r = centered(area, 60, 7);
    let inner = frame(buf, r, &format!(" {} ", t.key.label), app, hits);
    put(buf, inner, inner.x + 1, inner.y, &format!("> {}▏", t.text), Style::default().fg(th.accent).bg(th.surface));
    if let Some(e) = &t.error {
        let rows = wrap_words(e, usize::from(inner.width.saturating_sub(2)));
        for (n, line) in rows.iter().take(2).enumerate() {
            put(buf, inner, inner.x + 1, inner.y + 2 + n as u16, line, Style::default().fg(th.error).bg(th.surface));
        }
    }
    let hint = "Enter saves · Ctrl+U clears · Esc cancels";
    put(buf, inner, inner.x + 1, inner.bottom().saturating_sub(1), hint, Style::default().fg(th.muted).bg(th.surface));
}

/// Show as TOML: the page's lines, wrapped, and `[ Copy ]`.
pub fn toml_view(buf: &mut Buffer, area: Rect, app: &App, v: &TomlView, hits: &mut HitMap) {
    let th = &app.theme;
    let r = centered(area, area.width.saturating_sub(8).clamp(20, 80), area.height.saturating_sub(4).clamp(6, 22));
    let inner = frame(buf, r, " Show as TOML — Esc to close ", app, hits);
    let bg = Style::default().fg(th.fg).bg(th.surface);
    let Some(text) = &v.text else {
        put(buf, inner, inner.x + 1, inner.y, "Reading…", Style::default().fg(th.muted).bg(th.surface));
        return;
    };
    let copy =
        if app.report_can_copy() { "[ Copy ]  Enter copies exactly this text" } else { "No copy program configured ([diagnostics] copy)" };
    put(buf, inner, inner.x + 1, inner.y, copy, Style::default().fg(th.accent).bg(th.surface));
    let body = Rect::new(inner.x + 1, inner.y + 2, inner.width.saturating_sub(2), inner.height.saturating_sub(2));
    let rows = wrap_rows(text, usize::from(body.width));
    for (n, line) in rows.iter().skip(v.scroll).take(usize::from(body.height)).enumerate() {
        put(buf, body, body.x, body.y + n as u16, line, bg);
    }
}

/// The restart question and the reset-page one: wrapped in a box that grows with the words.
pub fn question(buf: &mut Buffer, area: Rect, app: &App, text: &str, yes_focused: bool, hits: &mut HitMap) {
    let th = &app.theme;
    let width = area.width.saturating_sub(4).clamp(20, 60);
    let rows = wrap_words(text, usize::from(width.saturating_sub(4)));
    let r = centered(area, width, rows.len() as u16 + 4);
    let inner = frame(buf, r, " Confirmation ", app, hits);
    for (n, line) in rows.iter().enumerate() {
        put(buf, inner, inner.x + 1, inner.y + n as u16, line, Style::default().fg(th.fg).bg(th.surface).add_modifier(Modifier::BOLD));
    }
    let y = inner.bottom().saturating_sub(1);
    let (on, off) = (th.filled(), Style::default().fg(th.fg).bg(th.surface));
    let mut x = inner.x + 1;
    let w = put(buf, inner, x, y, "[ Cancel ]", if yes_focused { off } else { on });
    hits.push(Rect::new(x, y, w, 1), Target::ConfirmNo);
    x = x.saturating_add(w + 2);
    let w = put(buf, inner, x, y, "[ Confirm ]", if yes_focused { on } else { off });
    hits.push(Rect::new(x, y, w, 1), Target::ConfirmYes);
}

/// The keys the shortcut bar offers on this tab: `r Reset` only on a row that has a saved value.
pub(crate) fn hints(pairs: &mut Vec<(String, &'static str)>, app: &App, km: &Keymap) {
    pairs.push((format!("{}/{}", km.label(Action::Decrease), km.label(Action::Increase)), "Change"));
    pairs.push((km.label(Action::Activate), "Edit"));
    if app.settings_focus_saved() {
        pairs.push((km.label(Action::UnitRestart), "Reset"));
    }
    pairs.push(("Ctrl+PgUp/PgDn".into(), "Page"));
}
