//! The Diag tab's overview and the confirmation of a unit action: Session health, failed units,
//! loops, crashes, the boot line, the journal presets and the bug report button.
//!
//! `row::render` calls `render`, which draws the overview itself and hands the other views to
//! `journal.rs` and `report_views.rs`. The overview is a list of lines (`lines`), each with the item
//! it stands for, drawn with a scroll that keeps the focused row in view. `unit_confirm` is the box
//! that `overlays.rs` opens before a restart or a reset, and `hints` gives the keys of the shortcut bar (the keycaps row in the rail).
//!
//! Never:
//! - change the state or run a tool: everything here reads the `App`;
//! - let outside text reach a cell as it is: every string that came from a tool, a unit file or the
//!   user's config passes `cell` (or `cell_mid`) first, whatever the parser already did, so nothing
//!   a unit can name reaches the terminal as an escape sequence.
//!
//! See: docs/features/control-center.md.

use super::home::LocalTime;
use super::journal;
use super::report_views;
use crate::app::App;
use crate::app::diagnostics::{DiagItem, Section, View, middle_cut, unit_question_cut};
use crate::app::keymap::Keymap;
use crate::backends::UnitAction;
use crate::diagnostics::crashes::signal_name;
use crate::diagnostics::query::Scope;
use crate::look::shape::Shape;
use crate::state::intent::action::Action;
use crate::state::item::Item;
use crate::state::loadable::Loadable;
use crate::ui::draw::{centered, put, truncate};
use crate::ui::hit::Target;
use crate::ui::hit_map::HitMap;
use crate::ui::ink::{self, Ink};
use crate::ui::overlays::frame;
use crate::ui::rail::tab_hue;
use crate::ui::render::Chrome;
use alpheus_common::text::clean_line;
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::{Color, Modifier, Style};

/// The months' short names, for a crash's time.
const MONTHS: [&str; 12] = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
/// The unit column of a row, in cells.
const UNIT_W: usize = 30;

/// The keys the shortcut bar (the keycaps row in the rail) offers on this tab, by the view that is open.
pub(super) fn hints(pairs: &mut Vec<(String, &'static str)>, app: &App, km: &Keymap) {
    match &app.diag.view {
        View::Journal(j) => journal::hints(pairs, j),
        View::Report(_) => report_views::report_hints(pairs, app, km),
        View::Boot(_) => report_views::boot_hints(pairs),
        View::Overview => {
            pairs.push((km.label(Action::Activate), "Open"));
            if app.unit_keys_apply() {
                pairs.push((km.label(Action::UnitRestart), "Restart"));
                pairs.push((km.label(Action::UnitReset), "Clear"));
            }
            pairs.push((km.label(Action::Refresh), "Refresh"));
        }
    }
}

/// Outside text, made safe for a cell and cut to `max` characters.
fn cell(s: &str, max: usize) -> String {
    clean_line(s, max)
}

/// Like `cell`, but a name too long is cut in the middle: the end of a unit name tells two apart.
fn cell_mid(s: &str, max: usize) -> String {
    middle_cut(&clean_line(s, 256), max)
}

/// "Nov 20 14:02" for a time in microseconds since the epoch. In the tests the zone is UTC, so a
/// snapshot does not depend on the machine it was taken on.
pub fn crash_time(us: u64) -> String {
    let secs = libc::time_t::try_from(us / 1_000_000).unwrap_or(0);
    // SAFETY: gmtime_r and localtime_r write only into the zeroed `tm` owned here.
    let tm = unsafe {
        let mut tm: libc::tm = std::mem::zeroed();
        let ok = if cfg!(test) { libc::gmtime_r(&secs, &mut tm) } else { libc::localtime_r(&secs, &mut tm) };
        if ok.is_null() {
            return "?".into();
        }
        tm
    };
    let month = MONTHS[usize::try_from(tm.tm_mon).unwrap_or(0) % 12];
    format!("{month} {:>2} {:02}:{:02}", tm.tm_mday, tm.tm_hour, tm.tm_min)
}

/// How a piece of text is coloured: `tone_color` turns it into the theme's colour.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Tone {
    Fg,
    Muted,
    Ok,
    Err,
    Warn,
}

/// A piece of text in one tone.
struct Seg(String, Tone);

fn seg(text: impl Into<String>, tone: Tone) -> Seg {
    Seg(text.into(), tone)
}

/// What a line of the overview is.
enum Kind {
    Plain,
    /// A section heading, with an optional summary at the right.
    Heading(Option<(String, Tone)>),
    /// Preset chips: the row's item (when it has one) and the label.
    Chips(Vec<(Option<usize>, String)>),
    /// The bug report button.
    Button,
}

/// One line of the overview: what it is, its pieces and the item it stands for (if focusable).
struct Ln {
    kind: Kind,
    segs: Vec<Seg>,
    item: Option<usize>,
}

/// A line of pieces, for the item `item` if it has one.
fn plain(segs: Vec<Seg>, item: Option<usize>) -> Ln {
    Ln { kind: Kind::Plain, segs, item }
}

/// A line of one piece, with no item.
fn note(text: impl Into<String>, tone: Tone) -> Ln {
    plain(vec![seg(text, tone)], None)
}

/// An empty line.
fn blank() -> Ln {
    plain(Vec::new(), None)
}

/// A section heading, with an optional summary at the right.
fn heading(title: impl Into<String>, right: Option<(String, Tone)>) -> Ln {
    Ln { kind: Kind::Heading(right), segs: vec![seg(title, Tone::Fg)], item: None }
}

/// The error line of a section and whether its list is stale (dimmed).
fn errors<T>(out: &mut Vec<Ln>, label: Option<&str>, s: &Section<T>) -> bool {
    if let Some(e) = &s.error {
        let prefix = match label {
            Some(label) => format!("{label}: "),
            None => String::new(),
        };
        out.push(note(format!("✗ {prefix}{}", cell(&e.to_string(), 120)), Tone::Err));
    }
    s.error.is_some()
}

/// `s` padded with spaces to `w` cells.
fn pad(s: &str, w: usize) -> String {
    format!("{s:<w$}")
}

/// The focusable row of a diagnostics item, if the overview lists it.
type Idx<'a> = &'a dyn Fn(DiagItem) -> Option<usize>;

/// The overview as lines, in the order `App::diag_items` lists its focusable rows; `width` is the
/// room the lines have.
fn lines(app: &App, width: u16) -> Vec<Ln> {
    let items = app.items();
    let idx = |d: DiagItem| items.iter().position(|i| matches!(i, Item::Diag(x) if *x == d));
    let mut out: Vec<Ln> = Vec::new();
    health_lines(&mut out, app, &idx);
    out.push(blank());
    failed_lines(&mut out, app, &idx);
    out.push(blank());
    loop_lines(&mut out, app, &idx);
    out.push(blank());
    crash_lines(&mut out, app, &idx);
    out.push(blank());
    out.push(boot_line(app, &idx));
    out.push(blank());
    journal_lines(&mut out, width, &idx);
    out.push(blank());
    out.push(Ln { kind: Kind::Button, segs: Vec::new(), item: idx(DiagItem::Report) });
    out
}

/// Session health: the heading with its summary, one row per check and its fix.
fn health_lines(out: &mut Vec<Ln>, app: &App, idx: Idx) {
    let health = app.health_rows();
    let summary = if health.is_empty() {
        ("…".to_string(), Tone::Muted)
    } else {
        let s = crate::app::diagnostics::health_summary(&health);
        let tone = if s.starts_with('✓') { Tone::Ok } else { Tone::Err };
        (s, tone)
    };
    out.push(heading("Session health", Some(summary)));
    for (n, row) in health.iter().enumerate() {
        let (glyph, tone) = if row.ok { ("✓ ", Tone::Ok) } else { ("✗ ", Tone::Err) };
        out.push(plain(vec![seg(glyph, tone), seg(cell(&row.text, 160), Tone::Fg)], idx(DiagItem::HealthRow(n))));
        if let Some(fix) = &row.fix {
            out.push(note(format!("    fix: {}", cell(fix, 160)), Tone::Muted));
        }
    }
}

/// Failed units, system then user.
fn failed_lines(out: &mut Vec<Ln>, app: &App, idx: Idx) {
    let d = &app.diag;
    let total = d.failed_system.list().len() + d.failed_user.list().len();
    let title = if total > 0 { format!("Failed units ({total})") } else { "Failed units".to_string() };
    out.push(heading(title, None));
    let scopes = [(Scope::System, "system", &d.failed_system), (Scope::User, "user", &d.failed_user)];
    unit_rows(out, scopes, idx, "no failed unit", |u, scope, label, dim| {
        let segs = vec![
            seg("● ", Tone::Err),
            seg(pad(&cell_mid(&u.unit, UNIT_W), UNIT_W), dim),
            seg(format!("  {label:<6}  "), Tone::Muted),
            seg(cell(&u.description, 120), Tone::Muted),
        ];
        (segs, DiagItem::Failed(scope, u.unit.clone()))
    });
}

/// Units restarting in a loop, system then user.
fn loop_lines(out: &mut Vec<Ln>, app: &App, idx: Idx) {
    let d = &app.diag;
    out.push(heading("Restarting in a loop", None));
    let scopes = [(Scope::System, "system", &d.loops_system), (Scope::User, "user", &d.loops_user)];
    unit_rows(out, scopes, idx, "none", |l, scope, label, dim| {
        let segs = vec![
            seg("↻ ", Tone::Warn),
            seg(pad(&cell_mid(&l.unit, UNIT_W), UNIT_W), dim),
            seg(format!("  {label:<6}  "), Tone::Muted),
            seg(format!("{} restarts, {}", l.restarts, cell(&l.active, 24)), Tone::Muted),
        ];
        (segs, DiagItem::Loop(scope, l.unit.clone()))
    });
}

/// The rows of a system-then-user unit section: each scope's error first, then its rows (dimmed
/// when its read failed; `row` builds the pieces and the item of one unit),
/// then a note when both lists are empty and neither read failed.
fn unit_rows<T>(
    out: &mut Vec<Ln>,
    scopes: [(Scope, &str, &Section<T>); 2],
    idx: Idx,
    none: &str,
    row: impl Fn(&T, Scope, &str, Tone) -> (Vec<Seg>, DiagItem),
) {
    let mut stale = [false; 2];
    for (n, (_, label, s)) in scopes.iter().enumerate() {
        stale[n] = errors(out, Some(label), s);
    }
    for (n, (scope, label, s)) in scopes.iter().enumerate() {
        if s.missing() {
            continue;
        }
        let dim = if stale[n] { Tone::Muted } else { Tone::Fg };
        for u in s.list() {
            let (segs, item) = row(u, *scope, label, dim);
            out.push(plain(segs, idx(item)));
        }
    }
    let [(_, _, system), (_, _, user)] = scopes;
    if system.list().len() + user.list().len() == 0 {
        if system.loading() && user.loading() {
            out.push(note("…", Tone::Muted));
        } else if system.error.is_none() && user.error.is_none() {
            out.push(note(none, Tone::Muted));
        }
    }
}

/// Crashes of the last seven days.
fn crash_lines(out: &mut Vec<Ln>, app: &App, idx: Idx) {
    let d = &app.diag;
    out.push(heading("Crashes (7 days)", None));
    let stale = errors(out, None, &d.crashes);
    if d.crashes.missing() {
        return;
    }
    let dim = if stale { Tone::Muted } else { Tone::Fg };
    for (i, c) in d.crashes.list().iter().enumerate() {
        out.push(plain(
            vec![
                seg("✗ ", Tone::Err),
                seg(crash_time(c.time_us), dim),
                seg(format!("  {}  ", pad(&cell(&c.exe_name, 20), 16)), dim),
                seg(format!("{:<8}", signal_name(c.signal)), Tone::Warn),
                seg(if c.core_present { "core present" } else { "core missing" }, Tone::Muted),
            ],
            idx(DiagItem::Crash(i)),
        ));
    }
    if d.crashes.list().is_empty() {
        if d.crashes.loading() {
            out.push(note("…", Tone::Muted));
        } else if d.crashes.error.is_none() {
            out.push(note("no crash in 7 days", Tone::Muted));
        }
    }
}

/// The boot line.
fn boot_line(app: &App, idx: Idx) -> Ln {
    let boot = match &app.diag.boot {
        Loadable::Loading => seg("…", Tone::Muted),
        Loadable::Failed(e) => seg(format!("✗ {}", cell(e, 120)), Tone::Err),
        Loadable::Ready(l) => seg(cell(l, 160), Tone::Fg),
    };
    plain(vec![seg("Boot   ", Tone::Muted), boot], idx(DiagItem::Boot))
}

/// The journal's presets, as chips that wrap.
fn journal_lines(out: &mut Vec<Ln>, width: u16, idx: Idx) {
    out.push(heading("Journal", None));
    let room = usize::from(width.saturating_sub(2));
    let mut row: Vec<(Option<usize>, String)> = Vec::new();
    let mut used = 0usize;
    for p in crate::diagnostics::query::Preset::ALL {
        let label = format!(" {} ", p.label());
        let w = label.chars().count() + 2;
        if !row.is_empty() && used + w > room {
            out.push(Ln { kind: Kind::Chips(std::mem::take(&mut row)), segs: Vec::new(), item: None });
            used = 0;
        }
        used += w;
        row.push((idx(DiagItem::Preset(p)), label));
    }
    if !row.is_empty() {
        out.push(Ln { kind: Kind::Chips(row), segs: Vec::new(), item: None });
    }
}

/// The theme's colour for a tone, as readable (at least 3:1) over `over`.
fn tone_color(app: &App, tone: Tone, over: Color) -> Color {
    let th = &app.theme;
    let c = match tone {
        Tone::Fg => return th.fg,
        Tone::Muted => th.muted,
        Tone::Ok => th.ok,
        Tone::Err => th.error,
        Tone::Warn => th.warn,
    };
    th.ink(c, over, 3.0)
}

/// Draws the view that is open: the overview, the journal, or the boot or bug report. `now` is the
/// time the journal compares entries against.
pub fn render(buf: &mut Buffer, body: Rect, app: &App, hits: &mut HitMap, chrome: Chrome, now: Option<LocalTime>) {
    match &app.diag.view {
        View::Overview => overview(buf, body, app, hits, chrome),
        View::Journal(_) => journal::render(buf, body, app, hits, chrome, now),
        View::Boot(_) | View::Report(_) => report_views::render(buf, body, app, hits, chrome),
    }
}

/// Draws the overview's lines from the first that keeps the focused row in view, adding the
/// clickable region of each focusable one to `hits`.
fn overview(buf: &mut Buffer, body: Rect, app: &App, hits: &mut HitMap, chrome: Chrome) {
    let rail = chrome == Chrome::Rail;
    let hue = tab_hue(&app.theme, app.tab);
    let ls = lines(app, body.width);
    let focus_row = ls
        .iter()
        .position(|l| l.item == Some(app.focus) || matches!(&l.kind, Kind::Chips(c) if c.iter().any(|(i, _)| *i == Some(app.focus))))
        .unwrap_or(0);
    let h = usize::from(body.height);
    let offset = if focus_row >= h { focus_row + 1 - h } else { 0 };
    let mut pen = Pen { buf, body, app, hits, rail, hue };
    for (n, l) in ls.iter().skip(offset).take(h).enumerate() {
        pen.line(l, body.y + n as u16);
    }
}

/// What the overview's lines are drawn with: where, for which state, and the hits they leave.
struct Pen<'a> {
    buf: &'a mut Buffer,
    body: Rect,
    app: &'a App,
    hits: &'a mut HitMap,
    /// The rail chrome (bands and chips) rather than the plain one (`▶` and brackets).
    rail: bool,
    hue: Color,
}

impl Pen<'_> {
    /// Draws the line `l` on row `y`.
    fn line(&mut self, l: &Ln, y: u16) {
        let focused = l.item == Some(self.app.focus) && l.item.is_some();
        match &l.kind {
            Kind::Heading(right) => self.heading(l, y, right.as_ref()),
            Kind::Plain => self.plain(l, y, focused),
            Kind::Chips(chips) => self.chips(chips, y),
            Kind::Button => self.button(l, y, focused),
        }
    }

    fn heading(&mut self, l: &Ln, y: u16, right: Option<&(String, Tone)>) {
        let (th, body) = (&self.app.theme, self.body);
        let title = match l.segs.first() {
            Some(seg) => seg.0.as_str(),
            None => "",
        };
        if self.rail {
            // The rule runs up to one space before the summary.
            let rule_end = right.map(|(t, _)| body.right().saturating_sub(t.chars().count() as u16 + 1));
            crate::ui::controls::heading_to(self.buf, body, body.x, y, title, self.hue, th, rule_end);
        } else {
            put(self.buf, body, body.x, y, title, Style::default().fg(th.muted).add_modifier(Modifier::BOLD));
        }
        if let Some((text, tone)) = right {
            let w = text.chars().count() as u16;
            let x = body.right().saturating_sub(w);
            put(self.buf, body, x, y, text, Style::default().fg(tone_color(self.app, *tone, th.bg)));
        }
    }

    fn plain(&mut self, l: &Ln, y: u16, focused: bool) {
        let (app, body, rail, hue) = (self.app, self.body, self.rail, self.hue);
        let th = &app.theme;
        let line = th.shape == Shape::Line;
        let behind = if focused && rail && !line { th.selection } else { th.bg };
        if let Some(i) = l.item {
            self.hits.push(Rect::new(body.x, y, body.width, 1), Target::Item(i));
            if focused {
                if rail {
                    ink::band(self.buf, Rect::new(body.x, y, body.width, 1), th.selection, hue, th.bg, th.shape);
                } else {
                    put(self.buf, body, body.x, y, "▶", Style::default().fg(th.accent));
                }
            }
        }
        let mut x = body.x + 2;
        for Seg(text, tone) in &l.segs {
            let mut style = Style::default().fg(tone_color(app, *tone, behind));
            if focused {
                style = style.add_modifier(Modifier::BOLD);
                if rail && !line {
                    style = style.bg(th.selection);
                }
            }
            // Cut with a visible `…` rather than by the clip.
            let room = usize::from(body.right().saturating_sub(x));
            x = x.saturating_add(put(self.buf, body, x, y, &truncate(text, room), style));
        }
    }

    fn chips(&mut self, chips: &[(Option<usize>, String)], y: u16) {
        let (app, body, rail, hue) = (self.app, self.body, self.rail, self.hue);
        let th = &app.theme;
        let line = th.shape == Shape::Line;
        let mut x = body.x + 2;
        for (item, label) in chips {
            let on = *item == Some(app.focus) && item.is_some();
            let w = if rail {
                let (fg, fill) = if on { (th.on_accent, hue) } else { (th.ink(th.muted, th.raised, 3.0), th.raised) };
                let fill = if line && !on { th.muted } else { fill };
                ink::chip(self.buf, body, x, y, label, Ink { fg, fill, behind: th.bg, bold: on }, th.shape)
            } else {
                let style = if on { th.filled() } else { Style::default().fg(th.accent) };
                put(self.buf, body, x, y, &format!("[{}]", label.trim()), style)
            };
            if let Some(i) = item {
                self.hits.push(Rect::new(x, y, w, 1), Target::Item(*i));
            }
            x = x.saturating_add(w + 1);
        }
    }

    fn button(&mut self, l: &Ln, y: u16, focused: bool) {
        let (app, body, rail, hue) = (self.app, self.body, self.rail, self.hue);
        let th = &app.theme;
        let Some(i) = l.item else { return };
        let label = " 󰃤 Bug report… ";
        let w = if rail {
            let (fg, fill) = if focused { (th.on_accent, hue) } else { (th.fg, th.raised) };
            let fill = if th.shape == Shape::Line { hue } else { fill };
            ink::chip(self.buf, body, body.x + 2, y, label, Ink { fg, fill, behind: th.bg, bold: focused }, th.shape)
        } else {
            put(self.buf, body, body.x + 2, y, "[ Bug report… ]", if focused { th.filled() } else { Style::default().fg(th.accent) })
        };
        if !rail && focused {
            put(self.buf, body, body.x, y, "▶", Style::default().fg(th.accent));
        }
        self.hits.push(Rect::new(body.x, y, w + 2, 1), Target::Item(i));
    }
}

/// Greedy word wrap of `text` in `width` cells (a word longer than a line is cut).
fn wrap(text: &str, width: usize) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for word in text.split_whitespace() {
        let word = truncate(word, width);
        match out.last_mut() {
            Some(last) if last.chars().count() + 1 + word.chars().count() <= width => {
                last.push(' ');
                last.push_str(&word);
            }
            _ => out.push(word),
        }
    }
    out
}

/// "Restart mnt-data.mount (system)? …", with Cancel focused first.
#[allow(clippy::too_many_arguments)]
pub fn unit_confirm(
    buf: &mut Buffer,
    area: Rect,
    app: &App,
    scope: Scope,
    unit: &str,
    action: UnitAction,
    yes_focused: bool,
    hits: &mut HitMap,
) {
    let th = &app.theme;
    let width = 60.min(area.width);
    let room = usize::from(width.saturating_sub(4));
    let text = wrap(&unit_question_cut(scope, unit, action, room.max(8)), room);
    let r = centered(area, width, (text.len() as u16 + 4).min(area.height));
    let inner = frame(buf, r, " Confirmation ", app, hits);
    for (n, line) in text.iter().enumerate() {
        put(buf, inner, inner.x + 1, inner.y + n as u16, line, Style::default().fg(th.fg).bg(th.surface).add_modifier(Modifier::BOLD));
    }
    let y = inner.y + inner.height.saturating_sub(1);
    let on = th.filled();
    let off = Style::default().fg(th.fg).bg(th.surface);
    let mut x = inner.x + 1;
    let w = put(buf, inner, x, y, "[ Cancel ]", if yes_focused { off } else { on });
    hits.push(Rect::new(x, y, w, 1), Target::ConfirmNo);
    x = x.saturating_add(w + 2);
    let w = put(buf, inner, x, y, "[ Confirm ]", if yes_focused { on } else { off });
    hits.push(Rect::new(x, y, w, 1), Target::ConfirmYes);
}

#[cfg(test)]
mod tests;
