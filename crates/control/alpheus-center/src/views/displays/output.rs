//! The row of one output: its columns, and which one gives up its room first.

use crate::app::center::tabs::displays::placement_labels;
use crate::ui::draw::truncate;
use crate::ui::hit::Target;
use crate::ui::row::ItemRow;
use alpheus_ipc::displays::output::{active_count, short_names};
use ratatui::layout::Rect;
use ratatui::style::Style;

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
pub(crate) fn draw_output(row: &mut ItemRow<'_>, name: &str) {
    let app = row.app();
    let th = &app.theme;
    let outs = app.outputs();
    let Some(k) = outs.iter().position(|o| o.name == name) else { return };
    let o = &outs[k];
    let labels = short_names(outs);
    let places = placement_labels(outs);
    let (body, y, lx) = (row.body(), row.y(), row.lx());
    let cols = Cols::fit(body.width.saturating_sub(2), places.iter().map(|p| p.chars().count()).max().unwrap_or(0) as u16);
    // A dim word or the accent only where they read on what the row sits on, else `fg`.
    let under = row.under();
    let dim = th.ink(th.muted, under, 3.0);
    let lit = th.ink(th.accent, under, 4.5);
    row.hit_row();
    row.put(lx, &truncate(&format!("{} {}", k + 1, labels[k]), 12), row.name_style());
    if let Some(c) = cols.conn {
        let conn = if o.displaylink { format!("{} ⚠", o.name) } else { o.name.clone() };
        row.put(lx + c, &truncate(&conn, 10), Style::default().fg(dim));
    }
    let last = o.active.is_some() && active_count(outs) <= 1;
    let (text, style) = match (&o.active, last) {
        (Some(_), true) => ("[■] only on", Style::default().fg(dim)),
        (Some(_), false) => ("[■] on", Style::default().fg(lit)),
        (None, _) => ("[ ] off", Style::default().fg(dim)),
    };
    let w = row.put(lx + cols.toggle, text, style);
    row.hit(Rect::new(lx + cols.toggle, y, w, 1), Target::OutputToggle(row.i()));
    let Some(a) = &o.active else { return };
    row.put(lx + cols.mode, &a.mode.label(), Style::default().fg(th.fg));
    if let Some(c) = cols.scale {
        row.put(lx + c, &format!("scale {}", a.scale.label()), Style::default().fg(th.fg));
    }
    let px = lx + cols.pos;
    let avail = usize::from(body.right().saturating_sub(px));
    row.put(px, &truncate(&places[k], avail), Style::default().fg(dim));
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
