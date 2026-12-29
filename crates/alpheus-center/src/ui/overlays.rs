//! The overlays and the corner messages: help, the command palette, the power confirmation, and
//! the toasts. The display overlays (Keep, an output's panel, the save box) and the unit
//! confirmation are drawn by `views/displays/` and `views/diagnostics/`; this file only calls them.
//!
//! They are drawn last, so their regions win a click (`HitMap::at`).
//!
//! Never:
//! - change the `App`.
//!
//! See: docs/features/control-center.md.

use super::draw::{centered, clear, put, truncate};
use super::hit::Target;
use super::hit_map::HitMap;
use crate::app::center::App;
use crate::state::intent::action::Action;
use crate::state::overlay::Overlay;
use crate::state::overlay::asked::Asked;
use crate::state::overlay::confirm::Confirm;
use crate::state::overlay::palette::Palette;
use crate::state::tab::Tab;
use crate::views::{diagnostics, displays, settings};
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::{Modifier, Style};
use ratatui::widgets::{Block, Widget};

/// Visible result rows in the palette.
const PALETTE_ROWS: usize = 10;

/// Draws the toasts, then the open overlay if there is one.
pub fn render(buf: &mut Buffer, area: Rect, app: &App, hits: &mut HitMap) {
    toasts(buf, area, app);
    match &app.overlay {
        Overlay::None => {}
        Overlay::Help => help(buf, area, app, hits),
        Overlay::Palette(p) => palette(buf, area, app, p, hits),
        Overlay::Confirm(c) => confirm(buf, area, app, c, hits),
        Overlay::Keep(k) => displays::dialogs::keep(buf, area, app, k, hits),
        Overlay::Panel(p) => displays::dialogs::panel(buf, area, app, p, hits),
        Overlay::SaveProfile(d) => displays::dialogs::save(buf, area, app, d, hits),
        Overlay::SettingText(t) => settings::text_box(buf, area, app, t, hits),
        Overlay::SettingToml(v) => settings::toml_view(buf, area, app, v, hits),
        Overlay::AppPicker(p) => settings::app_picker(buf, area, app, p, hits),
        Overlay::DndDurations(at) => dnd_durations(buf, area, app, *at, hits),
        Overlay::UnitConfirm { scope, unit, action, yes_focused } => {
            diagnostics::unit_confirm(buf, area, app, *scope, unit, *action, *yes_focused, hits);
        }
    }
}

/// Overlay frame: background cleared, border, title; returns the inside.
pub(crate) fn frame(buf: &mut Buffer, r: Rect, title: &str, app: &App, hits: &mut HitMap) -> Rect {
    let th = &app.theme;
    let style = Style::default().fg(th.fg).bg(th.surface);
    clear(buf, r, style);
    let block = Block::bordered().title(title.to_string()).border_style(Style::default().fg(th.accent).bg(th.surface)).style(style);
    let inner = block.inner(r);
    block.render(r, buf);
    hits.push(r, Target::Overlay);
    inner
}

/// The corner messages, one per row from the top right, each with `✓` or `✗`.
fn toasts(buf: &mut Buffer, area: Rect, app: &App) {
    let th = &app.theme;
    for (n, t) in app.toasts.iter().enumerate() {
        let y = area.y + 1 + n as u16;
        let text = format!(" {} {} ", if t.error { "✗" } else { "✓" }, t.text);
        let w = (text.chars().count() as u16).min(area.width.saturating_sub(2));
        let x = area.right().saturating_sub(w + 1);
        let style = Style::default().fg(if t.error { th.error } else { th.ok }).bg(th.surface).add_modifier(Modifier::BOLD);
        put(buf, area, x, y, &truncate(&text, usize::from(w)), style);
    }
}

/// The help box: one line per action with its keys, and the mouse line.
fn help(buf: &mut Buffer, area: Rect, app: &App, hits: &mut HitMap) {
    let line = |label: &str, keys: &[String]| format!("{label:<24}{}", keys.join(", "));
    let mut lines: Vec<String> = Vec::new();
    // The "Tab X" entries (one per tab) fit on one line, in place of the first one:
    // the whole help screen thus fits in 80×26.
    let mut tab_keys: Vec<String> = Vec::new();
    let mut tab_line: Option<usize> = None;
    // The pairs that share a line (the box must fit 80 by 26 whatever the actions): the second's
    // keys follow the first's.
    let mut held: Option<(&str, Vec<String>)> = None;
    for (a, keys) in app.keymap.all() {
        let k: Vec<String> = keys.iter().map(|c| c.label()).collect();
        if matches!(a, Action::GoTab(_)) {
            // The tab line goes where the first tab entry was.
            if tab_line.is_none() {
                tab_line = Some(lines.len());
            }
            tab_keys.extend(k);
        } else if let Some(label) = shared_first(*a) {
            held = Some((label, k));
        } else if shared_second(*a) {
            if let Some((label, mut first)) = held.take() {
                first.extend(k);
                if !first.is_empty() {
                    lines.push(line(label, &first));
                }
            }
        } else if !k.is_empty() {
            lines.push(line(&a.label(), &k));
        }
    }
    // No tab line when every tab key is unbound.
    if let Some(i) = tab_line
        && !tab_keys.is_empty()
    {
        lines.insert(i, line(&format!("Tabs 1 to {}", Tab::ALL.len()), &tab_keys));
    }
    lines.push(line("Mouse", &["click, drag, scroll".to_string()]));
    let r = centered(area, 64, lines.len() as u16 + 2);
    let inner = frame(buf, r, " Help — Esc to close ", app, hits);
    for (n, l) in lines.iter().enumerate().take(usize::from(inner.height)) {
        put(buf, inner, inner.x + 1, inner.y + n as u16, l, Style::default().fg(app.theme.fg).bg(app.theme.surface));
    }
}

/// The first action of a pair that shares a help line, with the line's label.
fn shared_first(a: Action) -> Option<&'static str> {
    match a {
        Action::PageUp => Some("Page up / down"),
        Action::Home => Some("Home / End"),
        Action::MoveUp => Some("Move entry up / down"),
        _ => None,
    }
}

/// The second action of such a pair.
fn shared_second(a: Action) -> bool {
    matches!(a, Action::PageDown | Action::End | Action::MoveDown)
}

/// The command palette: the typed text, then the matching entries, scrolled to keep the selection
/// visible.
fn palette(buf: &mut Buffer, area: Rect, app: &App, p: &Palette, hits: &mut HitMap) {
    let th = &app.theme;
    let matches = app.palette_matches();
    let shown = matches.len().clamp(1, PALETTE_ROWS) as u16;
    let r = centered(area, 56, shown + 4);
    let inner = frame(buf, r, " Command palette ", app, hits);
    put(buf, inner, inner.x + 1, inner.y, &format!("> {}▏", p.query), Style::default().fg(th.accent).bg(th.surface));
    if matches.is_empty() {
        put(buf, inner, inner.x + 1, inner.y + 2, "no command", Style::default().fg(th.muted).bg(th.surface));
        return;
    }
    let visible = usize::from(inner.height).saturating_sub(2);
    let offset = if p.selected >= visible { p.selected + 1 - visible } else { 0 };
    for (n, (label, _)) in matches.iter().enumerate().skip(offset).take(visible) {
        let y = inner.y + 2 + (n - offset) as u16;
        let style = if n == p.selected { th.selected() } else { Style::default().fg(th.fg).bg(th.surface) };
        let row = Rect::new(inner.x, y, inner.width, 1);
        clear(buf, row, style);
        put(buf, row, inner.x + 1, y, &truncate(label, usize::from(inner.width.saturating_sub(2))), style);
        hits.push(row, Target::PaletteEntry(n));
    }
}

/// The power confirmation: the question and a Cancel and a Confirm button, the focused one filled.
fn confirm(buf: &mut Buffer, area: Rect, app: &App, c: &Confirm, hits: &mut HitMap) {
    if let Some(text) = c.action.settings_question() {
        return settings::question(buf, area, app, &text, c.yes_focused, hits);
    }
    let th = &app.theme;
    let r = centered(area, 46, 6);
    let inner = frame(buf, r, " Confirmation ", app, hits);
    let question = match c.action {
        Asked::Session(a) => a.question().unwrap_or_default().to_string(),
        Asked::Row(i) => app.session.power.entry.get(i).map_or_else(String::new, |e| format!("{}?", e.name)),
        Asked::Setting { .. } | Asked::ResetPage(_) | Asked::Reset { .. } => String::new(),
    };
    put(buf, inner, inner.x + 1, inner.y, &question, Style::default().fg(th.fg).bg(th.surface).add_modifier(Modifier::BOLD));
    let y = inner.y + inner.height.saturating_sub(1);
    let on = th.filled();
    let off = Style::default().fg(th.fg).bg(th.surface);
    let mut x = inner.x + 1;
    let w = put(buf, inner, x, y, "[ Cancel ]", if c.yes_focused { off } else { on });
    hits.push(Rect::new(x, y, w, 1), Target::ConfirmNo);
    x = x.saturating_add(w + 2);
    let w = put(buf, inner, x, y, "[ Confirm ]", if c.yes_focused { on } else { off });
    hits.push(Rect::new(x, y, w, 1), Target::ConfirmYes);
}

/// Home's do-not-disturb durations: the panel's six entries, the state's own marked with `●`, the
/// cursor's filled.
fn dnd_durations(buf: &mut Buffer, area: Rect, app: &App, at: usize, hits: &mut HitMap) {
    use crate::app::center::tabs::home::dnd_end_hm;
    use alpheus_common::dnd::choices::{CHOICES, label, marked};
    let th = &app.theme;
    let state = app.data.dnd.ready().copied();
    let mark = marked(state.map(|s| s.on), state.as_ref().and_then(dnd_end_hm), app.session.dnd_until);
    let r = centered(area, 34, CHOICES.len() as u16 + 2);
    let inner = frame(buf, r, " Do not disturb ", app, hits);
    for (n, choice) in CHOICES.iter().enumerate() {
        let y = inner.y + n as u16;
        let style = if n == at { th.selected() } else { Style::default().fg(th.fg).bg(th.surface) };
        let row = Rect::new(inner.x, y, inner.width, 1);
        clear(buf, row, style);
        let dot = if mark == Some(n) { '●' } else { ' ' };
        let text = format!("{dot} {}", label(*choice, app.session.dnd_until));
        put(buf, row, inner.x + 1, y, &truncate(&text, usize::from(inner.width.saturating_sub(2))), style);
        hits.push(row, Target::DndChoice(n));
    }
}
