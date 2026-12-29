//! The box's rows: the command panel's sheet, or the Tools list below its root.

use crate::matching::mode::Mode;
use crate::state::launcher::Launcher;
use crate::state::origin::Origin;
use crate::tools::nav::ToolsState;
use crate::view::box_layout::{BoxLayout, TOOLS_INSET, blank, list_pane};
use crate::view::glyph_check::{AllDrawn, GlyphCheck};
use crate::view::hints::{key_hints, tools_hints};
use crate::view::rows::result_row;
use crate::view::sheet::field::Field;
use crate::view::sheet::look::Look;
use crate::view::{binds, panel};
use alpheus_bar::layout::grid::Grid;
use alpheus_bar::layout::grid::style::Style;
use alpheus_bar::layout::grid::truncate::truncate;
use alpheus_bar::widgets::boxed::{self, Boxed, Edge, Shape, ShapeKind};
use alpheus_paint::border::frame_ink::FrameInk;

/// The Tools search field's placeholder at the panel's root.
pub(super) const TOOLS_PLACEHOLDER: &str = "Search tools";

/// The box's rows (ring dropped). Every mode but the Tools mode's own list is the command panel's
/// sheet (`panel::launcher::render`, `panel::render`, `binds::render`); what is left is the Tools
/// mode below the panel's root, or with `[tools] panel = false`: its search field, its rows (a
/// level's at the left of the entry's card), its footer.
pub fn render(l: &Launcher, b: &BoxLayout) -> Boxed {
    render_with(l, b, &mut AllDrawn)
}

/// `render`, asking `glyphs` about the symbols the page shows.
pub fn render_with(l: &Launcher, b: &BoxLayout, glyphs: &mut dyn GlyphCheck) -> Boxed {
    if l.mode == Mode::Tools && panel::tools::shown(l) {
        return Boxed { edge: edge(l), ..panel::render(l, b) };
    }
    if l.mode == Mode::Tools && binds::shown(l) {
        return Boxed { edge: edge(l), ..binds::render(l, b) };
    }
    if panel::launcher::drawn(l) {
        return Boxed { edge: edge(l), ..panel::launcher::render(l, b, glyphs) };
    }
    // A level below the panel's root: its rows in the list pane, the entry's card at the right.
    let level = panel::tools::level_card(l, b);
    let listed = level.map_or(*b, |(_, end, _)| list_pane(b, end));
    let mut shapes = Vec::new();
    let mut rows = vec![blank(b)];
    let end = b.pane_end();
    let mut g = blank(b);
    tools_chip(l, b, &mut g, &mut shapes, (rows.len(), Look::Classic));
    rows.push(g);
    for r in 0..usize::from(b.list_rows) {
        let mut g = blank(b);
        let index = l.top + r;
        if index < l.results.len() {
            result_row(l, &listed, &mut g, index);
            if index == l.selected && !l.selection_lost() {
                let (from, to) = (1 + TOOLS_INSET, listed.pane_end().saturating_sub(TOOLS_INSET));
                shapes.push(ring_shape(rows.len(), from, to.saturating_sub(from), 1, ShapeKind::Band));
            }
        } else if r == 0 && l.results.is_empty() {
            let text = match l.tools() {
                Some(t) if t.reading => "reading…",
                _ if l.query.trim().is_empty() => "nothing here",
                _ => "no match",
            };
            g.write(2, end, text, Style::MUTED);
        }
        rows.push(g);
    }
    let mut g = blank(b);
    match &l.message {
        Some(m) => g.write(2, end.saturating_sub(1), &truncate(m, end.saturating_sub(3)), Style::ERROR),
        None => key_hints(&mut g, &mut shapes, rows.len(), 1 + TOOLS_INSET, end.saturating_sub(TOOLS_INSET), tools_hints(l)),
    };
    rows.push(g);
    rows.push(blank(b));
    if let Some((entry, _, card)) = level {
        let top = usize::from(b.list_top);
        panel::tools::level_detail(l, entry, card, (top, usize::from(b.list_rows)), &mut rows, &mut shapes);
    }
    let mut boxed = boxed::boxed(&rows, &[], (b.preview_columns > 0).then(|| b.pane_end()));
    boxed.shapes = shapes;
    boxed.edge = edge(l);
    boxed
}

/// A shape over cells given in the ring's coordinates, as every row is built: `boxed::boxed` drops
/// the ring, the shape follows it.
pub(super) fn ring_shape(row: usize, col: u16, width: u16, rows: u16, kind: ShapeKind) -> Shape {
    Shape { row: row.saturating_sub(1), col: col.saturating_sub(1), width, rows, kind, glyph: None, nudge: (0, 0) }
}

/// The Tools mode's search field on row `y`: a chip across the box, the magnifier, the breadcrumb
/// below the root, the query and its cursor (the placeholder at the panel's root), and at its right
/// the `Super` `X` capsules in a `--tools` open whose field is wide enough (`panel::field`), drawn
/// in `look`.
pub(super) fn tools_chip(l: &Launcher, b: &BoxLayout, g: &mut Grid, shapes: &mut Vec<Shape>, (y, look): (usize, Look)) {
    let panel = l.tools().is_some_and(ToolsState::at_panel);
    let keys: &[&str] = if l.origin == Origin::Tools { &["Super", "X"] } else { &[] };
    let crumb = if panel { None } else { Some(l.tools().map_or_else(String::new, |t| t.breadcrumb())) };
    let placeholder = if panel { TOOLS_PLACEHOLDER } else { "" };
    let field = Field { text: &l.query, placeholder: placeholder.into(), keys, crumb: crumb.as_deref(), masked: false };
    panel::field(b, g, shapes, y, &field, look);
}

/// What `l`'s box has at its edges (`boxed::Edge`): shapes, in every mode: the command panel's chips,
/// bands and card, and the Tools list's search chip on its first row and capsules on its last (so
/// Mod+Space's `/` jump keeps the frame its box was sized with, whichever of the two draws it).
pub fn edge(_l: &Launcher) -> Edge {
    Edge::Shapes
}

/// The box's frame: the urgent tint while a Tools question waits for its second Enter.
pub fn frame_ink(l: &Launcher) -> FrameInk {
    if l.mode == Mode::Tools && l.tools().is_some_and(|t| t.next_deadline().is_some()) { FrameInk::Urgent } else { FrameInk::Border }
}

/// Snapshot text: each row's text, then each row's style codes (Grid::text, Grid::styles), then the
/// lines the painter draws (a divider column).
pub fn snapshot(b: &Boxed) -> String {
    let texts: Vec<String> = b.rows.iter().map(Grid::text).collect();
    let styles: Vec<String> = b.rows.iter().map(Grid::styles).collect();
    let divider = b.divider.map_or_else(|| "none".to_string(), |c| c.to_string());
    format!("{}\n\n{}\n\ndivider: {divider}", texts.join("\n"), styles.join("\n"))
}

/// The pixel frame `model`'s box is sized, hit and painted with (`edge`).
pub fn box_frame(fonts: &mut alpheus_paint::fonts::Fonts, scale: i32, model: &Launcher) -> alpheus_paint::border::frame::Frame {
    alpheus_surface::paint::grid_paint::GridPaint::boxed_frame(fonts, scale, edge(model))
}
