//! The Diag overview's lines, built from what the worker read.
//! They cover health, failed units, loops, crashes, the boot and the journal.

use crate::app::center::App;
use crate::app::center::tabs::diagnostics::diag_item::DiagItem;
use crate::app::center::tabs::diagnostics::section::Section;
use crate::diagnostics::crashes::signal_name;
use crate::diagnostics::query::scope::Scope;
use crate::state::item::Item;
use crate::state::loadable::Loadable;
use crate::views::diagnostics::{Idx, Kind, Ln, Seg, Tone, UNIT_W, cell, cell_mid, crash_time};

fn seg(text: impl Into<String>, tone: Tone) -> Seg {
    Seg(text.into(), tone)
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

/// The overview as lines, in the order `App::diag_items` lists its focusable rows; `width` is the
/// room the lines have.
pub(super) fn lines(app: &App, width: u16) -> Vec<Ln> {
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
        let s = crate::app::center::tabs::diagnostics::health_inputs::health_summary(&health);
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
    for p in alpheus_common::diagnostics::query::preset::Preset::ALL {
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
