//! The row of one output: its columns, and which one gives up its room first.

use crate::app::center::App;
use crate::app::center::tabs::displays::placement_labels;
use crate::displays::output::{active_count, short_names};
use crate::look::shape::Shape;
use crate::ui::draw::{put, truncate};
use crate::ui::hit::Target;
use crate::ui::hit_map::HitMap;
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::{Modifier, Style};

/// Where an output row's columns start, from its left edge. The placement is what the tab is for, so
/// it is never the one to lose room: the scale goes first, then the connector (the map and the
/// name still say which screen it is).
struct Cols {
    conn: Option<u16>,
    toggle: u16,
    mode: u16,
    scale: Option<u16>,
    pos: u16,
}

/// An output's row: number and short name, connector (⚠ DisplayLink),
/// on/off switch, mode, scale, placement.
#[expect(clippy::too_many_arguments, reason = "a ratatui draw: the buffer, the place, the state and the hit map")]
pub fn draw_output(buf: &mut Buffer, body: Rect, y: u16, i: usize, name: &str, focused: bool, app: &App, hits: &mut HitMap, rail: bool) {
    let th = &app.theme;
    let outs = app.outputs();
    let Some(k) = outs.iter().position(|o| o.name == name) else { return };
    let o = &outs[k];
    let labels = short_names(outs);
    let places = placement_labels(outs);
    let lx = body.x + 2;
    let cols = Cols::fit(body.width.saturating_sub(2), places.iter().map(|p| p.chars().count()).max().unwrap_or(0) as u16);
    // Under the rail the focused row's band carries the focus: `fg` on it (the accent does not read on every `selection`).
    let label = if focused && !rail { Style::default().fg(th.accent).add_modifier(Modifier::BOLD) } else { Style::default().fg(th.fg) };
    // What the row sits on: the focused row's band under the rail. A dim word or the accent only where
    // they read there, else `fg`.
    let under = if rail && focused && th.shape != Shape::Line { th.selection } else { th.bg };
    let dim = th.ink(th.muted, under, 3.0);
    let lit = th.ink(th.accent, under, 4.5);
    hits.push(Rect::new(body.x, y, body.width, 1), Target::Item(i));
    put(buf, body, lx, y, &truncate(&format!("{} {}", k + 1, labels[k]), 12), label);
    if let Some(c) = cols.conn {
        let conn = if o.displaylink { format!("{} ⚠", o.name) } else { o.name.clone() };
        put(buf, body, lx + c, y, &truncate(&conn, 10), Style::default().fg(dim));
    }
    let last = o.active.is_some() && active_count(outs) <= 1;
    let (text, style) = match (&o.active, last) {
        (Some(_), true) => ("[■] only on", Style::default().fg(dim)),
        (Some(_), false) => ("[■] on", Style::default().fg(lit)),
        (None, _) => ("[ ] off", Style::default().fg(dim)),
    };
    let w = put(buf, body, lx + cols.toggle, y, text, style);
    hits.push(Rect::new(lx + cols.toggle, y, w, 1), Target::OutputToggle(i));
    let Some(a) = &o.active else { return };
    put(buf, body, lx + cols.mode, y, &a.mode.label(), Style::default().fg(th.fg));
    if let Some(c) = cols.scale {
        put(buf, body, lx + c, y, &format!("scale {}", a.scale.label()), Style::default().fg(th.fg));
    }
    let px = lx + cols.pos;
    let avail = usize::from(body.right().saturating_sub(px));
    put(buf, body, px, y, &truncate(&places[k], avail), Style::default().fg(dim));
}

impl Cols {
    /// The richest layout whose placement (`pos_w` cells at most) fits in `avail` cells.
    fn fit(avail: u16, pos_w: u16) -> Cols {
        let full = Cols { conn: Some(13), toggle: 23, mode: 37, scale: Some(51), pos: 64 };
        let no_scale = Cols { scale: None, pos: 51, ..full };
        let compact = Cols { conn: None, toggle: 13, mode: 27, scale: None, pos: 41 };
        if full.pos + pos_w <= avail {
            full
        } else if no_scale.pos + pos_w <= avail {
            no_scale
        } else {
            compact
        }
    }
}

#[cfg(test)]
mod tests {
    //! The one test that reads the private columns of `Cols`; the others are in `views/tests/displays.rs`.

    use super::Cols;

    #[test]
    fn an_output_row_gives_up_its_scale_then_its_connector_as_the_placement_needs_room() {
        // The placement's 10 cells must fit: the scale column starts at 64, the next layout at 51.
        assert_eq!(Cols::fit(74, 10).pos, 64, "exactly enough for the full layout");
        assert_eq!(Cols::fit(73, 10).pos, 51, "one cell short: no scale");
        assert_eq!(Cols::fit(61, 10).pos, 51, "exactly enough without the scale");
        let compact = Cols::fit(60, 10);
        assert_eq!((compact.pos, compact.conn), (41, None), "one cell short: no connector either");
    }
}
