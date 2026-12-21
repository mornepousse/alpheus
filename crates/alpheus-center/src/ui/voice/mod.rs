//! The Voice tab: what the reading is set to and the rows that change it.
//!
//! The tab draws its own rows (like Appearance and Diag) because its rows mix facts, a speed bar,
//! a chooser and buttons; `app/voice/mod.rs` lists the focusable ones, in the order drawn here. A
//! voice is shown by its name only: the engine's argument never reaches this side.
//!
//! Never:
//! - change the state: everything here reads the `App`;
//! - run a tool or read a clock.
//!
//! See: docs/features/control-center.md (Voice).

use super::Chrome;
use super::draw::{put, truncate};
use super::hit::{HitMap, Target};
use super::rail::tab_hue;
use super::shape;
use crate::app::action::{Action, Tab};
use crate::app::keymap::Keymap;
use crate::app::voice;
use crate::app::{App, Item, Loadable, VoiceItem};
use alpheus_common::wire::voice::{FeedKind, SPEED_MAX, SPEED_MIN, SpeedPlace, VoiceBody, VoiceFrom, VoiceSettings};
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::{Modifier, Style};

/// Cells of the speed bar.
const BAR: u16 = 15;

/// The speed as the engine's multiplier: 150 is `×1.50`.
pub(crate) fn times(speed: u16) -> String {
    format!("×{}.{:02}", speed / 100, speed % 100)
}

/// The filled cells of the speed bar, from `SPEED_MIN` to `SPEED_MAX`.
fn filled(speed: u16) -> u16 {
    let span = u32::from(SPEED_MAX - SPEED_MIN);
    let at = u32::from(speed.clamp(SPEED_MIN, SPEED_MAX) - SPEED_MIN);
    ((at * u32::from(BAR) + span / 2) / span) as u16
}

/// Draws the tab into `body` and records its clickable rows.
pub fn render(buf: &mut Buffer, body: Rect, app: &App, hits: &mut HitMap, chrome: Chrome) {
    let th = &app.theme;
    let muted = Style::default().fg(th.muted);
    let line = |buf: &mut Buffer, y: u16, text: &str, style: Style| {
        put(buf, body, body.x + 2, y, text, style);
    };
    match &app.data.voice {
        Loadable::Loading => {
            line(buf, body.y, "…", muted);
        }
        Loadable::Failed(e) => {
            line(buf, body.y, &format!("✗ {e}"), Style::default().fg(th.error));
        }
        Loadable::Ready(VoiceBody::Off) => {
            line(buf, body.y, "Read aloud is off: [voice] tts is not set in bar.toml", Style::default().fg(th.fg));
            line(buf, body.y + 2, "See docs/features/voice.md", muted);
        }
        Loadable::Ready(VoiceBody::On(s)) => on(buf, body, app, s, hits, chrome),
    }
}

/// The rows of a reading that is on.
fn on(buf: &mut Buffer, body: Rect, app: &App, s: &VoiceSettings, hits: &mut HitMap, chrome: Chrome) {
    let th = &app.theme;
    let fg = Style::default().fg(th.fg);
    let muted = Style::default().fg(th.muted);
    let label_w = app.tab.spec().label_width;
    let (lx, vx) = (body.x + 2, body.x + 2 + label_w);
    let feed = match s.feed {
        FeedKind::Lines => "fed engine",
        FeedKind::Run => "one run per sentence",
    };
    let mut y = body.y;
    put(buf, body, lx, y, "Read aloud", fg);
    put(buf, body, vx, y, &format!("on · {feed}"), fg);
    y += 1;
    if s.speed_at == SpeedPlace::Nowhere {
        put(buf, body, lx, y, "the speed is fixed: no {speed} in [voice] tts or player", muted);
        y += 1;
    }
    let items = app.items();
    for (i, item) in items.iter().enumerate() {
        let Item::Voice(v) = item else { continue };
        let focused = i == app.focus;
        let row = Rect::new(body.x, y, body.width, 1);
        focus_mark(buf, body, row, focused, app, chrome);
        let label = match v {
            VoiceItem::Speed => "Speed",
            VoiceItem::Choice => "Voice",
            VoiceItem::Try => "Try",
            VoiceItem::Edit => "Pronunciations",
            VoiceItem::Reset => "Reset",
        };
        let label_style = if focused { fg.add_modifier(Modifier::BOLD) } else { fg };
        put(buf, body, lx, y, label, label_style);
        let button = if focused { th.filled() } else { Style::default().fg(th.accent) };
        match v {
            VoiceItem::Speed => speed_value(buf, body, vx, y, s, app),
            VoiceItem::Choice => choice_value(buf, body, vx, y, s, app),
            VoiceItem::Try => {
                put(buf, body, vx, y, "[ Read a sample ]", button);
            }
            VoiceItem::Edit => {
                let room = usize::from(body.right().saturating_sub(vx + 12));
                let at = put(buf, body, vx, y, &truncate(s.lexicon.as_deref().unwrap_or(""), room.max(8)), fg);
                put(buf, body, vx + at + 2, y, "[ Edit ]", button);
            }
            VoiceItem::Reset => {
                put(buf, body, vx, y, "[ Back to bar.toml's speed and voice ]", button);
            }
        }
        hits.push(row, Target::Item(i));
        y += 1;
        if *v == VoiceItem::Try && s.lexicon.is_none() {
            put(buf, body, lx, y, "Pronunciations", fg);
            put(buf, body, vx, y, "not set in bar.toml", muted);
            y += 1;
        }
    }
}

/// The speed's value: the multiplier, a bar and where the speed comes from.
fn speed_value(buf: &mut Buffer, body: Rect, x: u16, y: u16, s: &VoiceSettings, app: &App) {
    let th = &app.theme;
    let n = filled(s.speed);
    let bar: String = (0..BAR).map(|k| if k < n { '█' } else { '░' }).collect();
    let at = put(buf, body, x, y, &times(s.speed), Style::default().fg(th.fg));
    let bx = x + at + 2;
    put(buf, body, bx, y, &bar, Style::default().fg(th.accent));
    put(buf, body, bx + BAR + 2, y, if s.speed_saved { "saved" } else { "bar.toml" }, Style::default().fg(th.muted));
}

/// The chooser: the voice's name between `‹ ›`, and where the voice comes from.
fn choice_value(buf: &mut Buffer, body: Rect, x: u16, y: u16, s: &VoiceSettings, app: &App) {
    let th = &app.theme;
    let shown = voice::shown(app).and_then(|k| s.voices.get(k)).map(String::as_str).unwrap_or("");
    let at = put(buf, body, x, y, &format!("‹ {} ›", truncate(shown, 24)), Style::default().fg(th.fg));
    let tag = match s.voice.map(|p| p.from) {
        _ if voice::moved(app) => "Enter to use",
        Some(VoiceFrom::Saved) => "saved",
        Some(VoiceFrom::Stale) => "(saved voice not offered)",
        _ => "bar.toml",
    };
    put(buf, body, x + at + 2, y, tag, Style::default().fg(th.muted));
}

/// The mark of the focused row: a band under it (rail) or the `▶` of the classic layout.
fn focus_mark(buf: &mut Buffer, body: Rect, row: Rect, focused: bool, app: &App, chrome: Chrome) {
    let th = &app.theme;
    if chrome == Chrome::Rail {
        if focused {
            shape::band(buf, row, th.selection, tab_hue(th, Tab::Voice), th.bg, th.shape);
        }
    } else {
        put(buf, body, body.x, row.y, if focused { "▶" } else { " " }, Style::default().fg(th.accent));
    }
}

/// The keys the shortcut bar (the keycaps row in the rail) offers on this tab.
pub(super) fn hints(pairs: &mut Vec<(String, &'static str)>, km: &Keymap) {
    pairs.push((format!("{}/{}", km.label(Action::Decrease), km.label(Action::Increase)), "Speed"));
    pairs.push((format!("{}/{}", km.label(Action::Left), km.label(Action::Right)), "Voice"));
    pairs.push((km.label(Action::Activate), "Activate"));
}

#[cfg(test)]
mod tests;
