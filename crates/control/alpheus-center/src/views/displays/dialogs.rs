//! The Displays tab's dialogs: keep or revert, the panel of one output, the profile to save.

use crate::app::center::App;
use crate::app::center::tabs::displays::keep::Keep;
use crate::app::center::tabs::displays::{Panel, PanelField, PlaceChoice, SaveDialog};
use crate::app::center::tabs::displays::{panel_fields, place_label};
use crate::ui::draw::{centered, put, truncate};
use crate::ui::hit::Target;
use crate::ui::hit_map::HitMap;
use crate::ui::overlays::frame;
use alpheus_ipc::displays::active::rotation_label;
use alpheus_ipc::displays::output::{short_from_description, short_names};
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::{Modifier, Style};

/// The two buttons of a box: their words, which one has the focus and whether `yes` can be used.
struct Buttons<'a> {
    no: &'a str,
    yes: &'a str,
    yes_focused: bool,
    yes_enabled: bool,
}

// ── Overlays ─────────────────────────────────────────────────────────

/// The two buttons of a small box, on its last row: `no` (Cancel) then `yes`, the focused one
/// filled. `yes_enabled` false greys `yes` out (the Keep box's countdown has not started).
fn buttons(buf: &mut Buffer, inner: Rect, pair: Buttons<'_>, app: &App, hits: &mut HitMap) {
    let Buttons { no, yes, yes_focused, yes_enabled } = pair;
    let y = inner.y + inner.height.saturating_sub(1);
    let th = &app.theme;
    let on = th.filled();
    let off = Style::default().fg(th.fg).bg(th.surface);
    let disabled = Style::default().fg(th.muted).bg(th.surface);
    let mut x = inner.x + 1;
    let w = put(buf, inner, x, y, &format!("[ {no} ]"), if yes_focused { off } else { on });
    hits.push(Rect::new(x, y, w, 1), Target::ConfirmNo);
    x = x.saturating_add(w + 2);
    let style = match (yes_enabled, yes_focused) {
        (false, _) => disabled,
        (true, true) => on,
        (true, false) => off,
    };
    let w = put(buf, inner, x, y, &format!("[ {yes} ]"), style);
    hits.push(Rect::new(x, y, w, 1), Target::ConfirmYes);
}

/// "Keep these settings?": summary, missing screens, DisplayLink warning,
/// countdown; focus starts on Cancel.
pub fn keep(buf: &mut Buffer, area: Rect, app: &App, k: &Keep, hits: &mut HitMap) {
    let th = &app.theme;
    let Some(t) = &app.displays.trial else { return };
    let text = Style::default().fg(th.fg).bg(th.surface);
    // Head: title, summary, missing screens — cut from the bottom if the
    // window is short. Foot: DisplayLink warning, blank line (sacrificed
    // first) and countdown, always visible.
    let mut head: Vec<(String, Style)> = vec![(t.title.clone(), text.add_modifier(Modifier::BOLD))];
    head.extend(t.summary.iter().map(|s| (s.clone(), text)));
    head.extend(t.notes.iter().map(|s| (s.clone(), Style::default().fg(th.muted).bg(th.surface))));
    let mut foot: Vec<(String, Style)> = Vec::new();
    if t.displaylink {
        foot.push(("⚠ DisplayLink output: known freeze risk on this machine".into(), Style::default().fg(th.error).bg(th.surface)));
    }
    let wait = match t.deadline {
        None => "Applying…".to_string(),
        Some(_) => format!("Automatic rollback in {} s", t.remaining),
    };
    foot.push((String::new(), text));
    foot.push((wait, Style::default().fg(th.accent).bg(th.surface)));
    let r = centered(area, 66, (head.len() + foot.len()) as u16 + 3);
    let inner = frame(buf, r, " Keep these settings? ", app, hits);
    let room = usize::from(inner.height.saturating_sub(1));
    if head.len() + foot.len() > room {
        foot.remove(foot.len() - 2); // the blank line
    }
    head.truncate(room.saturating_sub(foot.len()));
    let skip = foot.len().saturating_sub(room); // extreme case: the countdown first
    let lines: Vec<_> = head.iter().chain(foot.iter().skip(skip)).collect();
    for (n, (l, style)) in lines.iter().enumerate() {
        put(buf, inner, inner.x + 1, inner.y + n as u16, &truncate(l, usize::from(inner.width.saturating_sub(2))), *style);
    }
    let pair = Buttons { no: "Cancel", yes: "Keep", yes_focused: k.keep_focused, yes_enabled: t.deadline.is_some() };
    buttons(buf, inner, pair, app, hits);
}

/// The label of a panel field (the two buttons have none: they are drawn apart).
fn field_label(f: PanelField) -> &'static str {
    match f {
        PanelField::Mode => "Mode",
        PanelField::Scale => "Scale",
        PanelField::Rotation => "Rotation",
        PanelField::Place => "Placement",
        PanelField::Reference => "Reference",
        PanelField::Align => "Alignment",
        PanelField::Cancel | PanelField::Apply => "",
    }
}

/// Displayed value of a panel field.
pub(in crate::views) fn field_value(app: &App, p: &Panel, f: PanelField) -> String {
    match f {
        PanelField::Mode => {
            let modes = app.panel_modes(p);
            // The mode's place in the list, counted from 1; 0 if it is not in it.
            let k = match modes.iter().position(|m| *m == p.mode) {
                Some(k) => k + 1,
                None => 0,
            };
            format!("{}  {k}/{}", p.mode.label(), modes.len())
        }
        PanelField::Scale => p.scale.label(),
        PanelField::Rotation => rotation_label(p.transform),
        PanelField::Place => place_label(p.place).to_string(),
        PanelField::Reference => {
            let outs = app.outputs();
            let labels = short_names(outs);
            match &p.reference {
                None => "—".into(),
                Some(d) => match outs.iter().position(|o| o.description == *d) {
                    Some(i) => labels[i].clone(),
                    None => short_from_description(d),
                },
            }
        }
        PanelField::Align => match p.place {
            PlaceChoice::Rel(r) => p.align.label(r).to_string(),
            _ => String::new(),
        },
        PanelField::Cancel | PanelField::Apply => String::new(),
    }
}

/// Settings panel: one field per row (◀ value ▶), the reason for a refusal,
/// then Cancel and Apply (greyed out if the geometry refuses).
pub fn panel(buf: &mut Buffer, area: Rect, app: &App, p: &Panel, hits: &mut HitMap) {
    let th = &app.theme;
    let outs = app.outputs();
    let labels = short_names(outs);
    let title = match outs.iter().position(|o| o.name == p.output) {
        Some(i) => format!(" Settings — {} ({}) ", labels[i], p.output),
        None => format!(" Settings — {} ", p.output),
    };
    let fields: Vec<PanelField> = panel_fields(p).into_iter().filter(|f| !matches!(f, PanelField::Cancel | PanelField::Apply)).collect();
    let preview = app.panel_preview(p);
    let extra = u16::from(p.query.is_some()) + 1; // search, reason, or blank line
    let r = centered(area, 60, fields.len() as u16 + extra + 4);
    let inner = frame(buf, r, &title, app, hits);
    for (n, f) in fields.iter().enumerate() {
        let y = inner.y + n as u16;
        if y >= inner.bottom().saturating_sub(1) {
            break;
        }
        panel_field(buf, inner, y, app, p, *f, hits);
    }
    let mut y = inner.y + fields.len() as u16;
    if let Some(q) = &p.query {
        put(buf, inner, inner.x + 3, y, &format!("Search: {q}▏"), Style::default().fg(th.accent).bg(th.surface));
        y += 1;
    }
    if let Err(e) = &preview {
        put(
            buf,
            inner,
            inner.x + 3,
            y,
            &truncate(&format!("✗ {e}"), usize::from(inner.width.saturating_sub(4))),
            Style::default().fg(th.error).bg(th.surface),
        );
    }
    panel_buttons(buf, inner, app, p, preview.is_ok(), hits);
}

/// One field of the settings panel on row `y`: its label, then `◀ value ▶` with a hit for each arrow.
fn panel_field(buf: &mut Buffer, inner: Rect, y: u16, app: &App, p: &Panel, f: PanelField, hits: &mut HitMap) {
    let th = &app.theme;
    let text = Style::default().fg(th.fg).bg(th.surface);
    let focused = p.field == f;
    let style = if focused { Style::default().fg(th.accent).bg(th.surface).add_modifier(Modifier::BOLD) } else { text };
    hits.push(Rect::new(inner.x, y, inner.width, 1), Target::PanelField(f));
    put(buf, inner, inner.x + 1, y, if focused { "▶" } else { " " }, style);
    put(buf, inner, inner.x + 3, y, field_label(f), style);
    let vx = inner.x + 16;
    put(buf, inner, vx, y, "◀", Style::default().fg(th.accent).bg(th.surface));
    hits.push(Rect::new(vx, y, 1, 1), Target::PanelStep { field: f, dir: -1 });
    let w = put(buf, inner, vx + 2, y, &field_value(app, p, f), text);
    put(buf, inner, vx + 3 + w, y, "▶", Style::default().fg(th.accent).bg(th.surface));
    hits.push(Rect::new(vx + 3 + w, y, 1, 1), Target::PanelStep { field: f, dir: 1 });
}

/// The panel's last row: Cancel, and Apply (greyed out when the geometry is refused).
fn panel_buttons(buf: &mut Buffer, inner: Rect, app: &App, p: &Panel, applicable: bool, hits: &mut HitMap) {
    let th = &app.theme;
    let text = Style::default().fg(th.fg).bg(th.surface);
    let by = inner.y + inner.height.saturating_sub(1);
    let on = th.filled();
    let mut x = inner.x + 1;
    let cancel_style = if p.field == PanelField::Cancel { on } else { text };
    let w = put(buf, inner, x, by, "[ Cancel ]", cancel_style);
    hits.push(Rect::new(x, by, w, 1), Target::PanelCancel);
    x = x.saturating_add(w + 2);
    let apply_style = match (applicable, p.field == PanelField::Apply) {
        (false, _) => Style::default().fg(th.muted).bg(th.surface),
        (true, true) => on,
        (true, false) => text,
    };
    let w = put(buf, inner, x, by, "[ Apply ]", apply_style);
    hits.push(Rect::new(x, by, w, 1), Target::PanelApply);
}

/// "Save current": name, then "Replace the profile?" if it already exists.
pub fn save(buf: &mut Buffer, area: Rect, app: &App, d: &SaveDialog, hits: &mut HitMap) {
    let th = &app.theme;
    let r = centered(area, 52, 7);
    let inner = frame(buf, r, " Save current ", app, hits);
    let text = Style::default().fg(th.fg).bg(th.surface);
    if d.replace {
        put(buf, inner, inner.x + 1, inner.y, &format!("Replace profile \"{}\"?", d.name), text.add_modifier(Modifier::BOLD));
        let pair = Buttons { no: "Cancel", yes: "Replace", yes_focused: d.yes_focused, yes_enabled: true };
        buttons(buf, inner, pair, app, hits);
        return;
    }
    put(buf, inner, inner.x + 1, inner.y, "Profile name:", text);
    put(buf, inner, inner.x + 1, inner.y + 1, &format!("> {}▏", d.name), Style::default().fg(th.accent).bg(th.surface));
    let y = inner.y + inner.height.saturating_sub(1);
    put(buf, inner, inner.x + 1, y, "Enter Save · Esc Cancel", Style::default().fg(th.muted).bg(th.surface));
}
