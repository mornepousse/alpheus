//! The dashboard's tiles: a switch drawn as a block, filled with its hue when on.

use crate::app::center::App;
use crate::look::shape::Shape;
use crate::state::intent::action::Action;
use crate::state::loadable::Loadable;
use crate::ui::draw::{put, truncate};
use crate::ui::hit::Target;
use crate::ui::hit_map::HitMap;
use crate::ui::ink;
use crate::views::home::{TileSpec, width};
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::{Color, Modifier, Style};
use ratatui::widgets::{Block, BorderType, Borders, Widget};

/// A tile at least this wide puts its state beside the label and a subtitle under it; a narrower
/// one stacks the label over the glyph and the state.
const WIDE_TILE: u16 = 24;

/// What a tile's text is made of: its state's word and the three styles, on the tile's fill.
struct TileLook {
    state: Loadable<bool>,
    on: bool,
    unknown: bool,
    label: &'static str,
    word: String,
    wstyle: Style,
    glyph_style: Style,
    label_style: Style,
    dim_style: Style,
}

/// A tile: the glyph, the label and the state, in the tile's hue when on, with a subtitle and a
/// switch when it is wide and tall enough.
pub(super) fn tile(buf: &mut Buffer, r: Rect, app: &App, t: TileSpec, hits: &mut HitMap) {
    let th = &app.theme;
    if r.height < 3 || r.width < 4 {
        return;
    }
    let focused = app.focus == t.i;
    let state = app.toggle_loadable(t.id);
    let on = matches!(state, Loadable::Ready(true));
    // On: the whole tile in its hue. Off: a quiet tile; under the line style, no fill at all.
    let fill = match (on, th.shape == Shape::Line) {
        (true, _) => t.hue,
        (false, true) => th.raised,
        (false, false) => th.pill,
    };
    let bg = ink::tile_fill(buf, r, fill, th.bg, th.shape);
    let r = if th.shape == Shape::Float { Rect::new(r.x, r.y, r.width - 1, r.height - 1) } else { r };
    // The focus: a frame in the hue around the tile's edge, on the page's background so it shows on
    // a filled tile too.
    // A 3-row tile (floating, in the 87 by 26 window) has no room for a bottom edge and a state row: its frame
    // stays open at the bottom so the glyph, name or state row is kept.
    let open = r.height < 4;
    if focused {
        let bt = if th.shape == Shape::Round { BorderType::Rounded } else { ink::frame(th.shape, true).0 };
        let sides = if open { Borders::ALL - Borders::BOTTOM } else { Borders::ALL };
        Block::bordered().borders(sides).border_type(bt).border_style(Style::default().fg(t.hue).bg(th.bg)).render(r, buf);
    }
    let look = TileLook::new(app, &t, state, bg);
    // The last row text may use: the frame's row is kept when focused.
    let last = r.bottom().saturating_sub(1 + u16::from(focused && !open));
    if r.width >= WIDE_TILE {
        tile_wide(buf, r, app, &t, &look, last);
    } else {
        tile_narrow(buf, r, &t, &look, last);
    }
    hits.push(r, Target::Item(t.i));
}

impl TileLook {
    fn new(app: &App, t: &TileSpec, state: Loadable<bool>, bg: Color) -> TileLook {
        let th = &app.theme;
        let on = matches!(state, Loadable::Ready(true));
        let unknown = app.toggle_unknown(t.id);
        let (fg, dim) = match (on, bg != th.bg) {
            (true, true) => (th.on_accent, th.on_accent),
            (true, false) => (t.hue, th.muted),
            (false, _) => (th.fg, th.ink(th.muted, bg, 3.0)),
        };
        let (word, wstyle) = match &state {
            Loadable::Loading => ("…".to_string(), Style::default().fg(dim).bg(bg)),
            Loadable::Failed(e) => (format!("✗ {e}"), Style::default().fg(th.error).bg(bg)),
            Loadable::Ready(true) => ("ON".to_string(), Style::default().fg(fg).bg(bg).add_modifier(Modifier::BOLD)),
            Loadable::Ready(false) if unknown => ("·".to_string(), Style::default().fg(dim).bg(bg)),
            Loadable::Ready(false) => ("off".to_string(), Style::default().fg(dim).bg(bg)),
        };
        TileLook {
            on,
            unknown,
            label: crate::state::item::toggle_id::toggle_label(t.id),
            word,
            wstyle,
            glyph_style: Style::default().fg(if on { fg } else { th.ink(t.hue, bg, 3.0) }).bg(bg),
            label_style: Style::default().fg(fg).bg(bg).add_modifier(Modifier::BOLD),
            dim_style: Style::default().fg(dim).bg(bg),
            state,
        }
    }
}

/// A wide tile: glyph, label and state on one row; a subtitle under them; a switch at the foot.
/// `last` is the last row text may use.
fn tile_wide(buf: &mut Buffer, r: Rect, app: &App, t: &TileSpec, look: &TileLook, last: u16) {
    let y = r.y + 1;
    let x = r.x + 2;
    let word = if matches!(look.state, Loadable::Failed(_)) { "✗" } else { &look.word };
    let wx = r.right().saturating_sub(width(word) + 2);
    put(buf, r, x, y, t.glyph, look.glyph_style);
    put(buf, r, x + 2, y, &truncate(look.label, usize::from(wx.saturating_sub(x + 3))), look.label_style);
    put(buf, r, wx, y, word, look.wstyle);
    let toggle_key = app.keymap.label(Action::Toggle);
    let sub = match (&look.state, t.detail) {
        (Loadable::Ready(true), Some(d)) => Some(d.to_string()),
        (Loadable::Ready(true), None) => Some("active".to_string()),
        (Loadable::Failed(e), _) => Some(e.clone()),
        (Loadable::Ready(false), _) if !toggle_key.is_empty() => Some(format!("{toggle_key} to turn on")),
        _ => None,
    };
    let sy = if r.height >= 5 { r.y + 3 } else { r.y + 2 };
    // The subtitle is drawn only if its row is not below the last row text may use.
    if let Some(sub) = sub
        && sy <= last
    {
        put(buf, r, x + 2, sy, &truncate(&sub, usize::from(r.width.saturating_sub(6))), look.dim_style);
    }
    if r.height >= 6 && !look.unknown {
        let (sw, sstyle) = if look.on { ("━━━━━●", look.label_style) } else { ("○┄┄┄┄┄", look.dim_style) };
        put(buf, r, r.right().saturating_sub(9), r.bottom() - 2, sw, sstyle);
    }
}

/// A narrow tile: the label alone on its row (so "Do not disturb" stays whole in the 87 by 26
/// window), then the glyph and what is on, or the state.
fn tile_narrow(buf: &mut Buffer, r: Rect, t: &TileSpec, look: &TileLook, last: u16) {
    let y = r.y + 1;
    let x = r.x + 1;
    put(buf, r, x, y, &truncate(look.label, usize::from(r.width.saturating_sub(2))), look.label_style);
    if y < last {
        put(buf, r, x, y + 1, t.glyph, look.glyph_style);
        let room = usize::from(r.width.saturating_sub(4));
        match (look.on, t.detail) {
            (true, Some(d)) => put(buf, r, x + 2, y + 1, &truncate(d, room), look.label_style.remove_modifier(Modifier::BOLD)),
            _ => put(buf, r, x + 2, y + 1, &truncate(&look.word, room), look.wstyle),
        };
    }
}
