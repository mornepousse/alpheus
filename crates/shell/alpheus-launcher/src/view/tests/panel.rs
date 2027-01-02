//! The Super+X panel's spacing: the half row under the search field, the gap between tools, the
//! card's own rows, and a click on the row drawn under the pointer. The panel's pieces and
//! text are `tests.rs`'.

use super::frame::{painted, painted_with};
use super::render::{
    PINNED, capsules, card, every_builtin, launcher, panel_box, panel_box_under, panel_box_with, snapshot_with_shapes, tiles, typed,
};
use crate::state::launcher::Launcher;
use crate::tools::panel::page::ITEM_GAP;
use crate::view::box_layout::{BoxLayout, blank, launcher_layout, panel_room, tools_layout};
use crate::view::click::{Click, hit};
use crate::view::panel;
use crate::view::panel::fit;
use crate::view::render::{render, snapshot};
use crate::view::sheet::Sheet;
use crate::view::sheet::field::Field;
use crate::view::sheet::item::Item;
use crate::view::sheet::look::Look;
use crate::view::sheet::sheet_row::SheetRow;
use crate::view::sheet::tile::Tile;
use crate::view::sheet::trail::Trail;
use alpheus_bar::layout::grid::style::Style;
use alpheus_bar::layout::grid::tint::Tint;
use alpheus_bar::layout::grid::{Grid, text_width};
use alpheus_bar::widgets::boxed::{Boxed, Shape, ShapeKind};
use alpheus_bar::widgets::list::EIGHTHS;
use alpheus_common::theme::roles::Roles;
use alpheus_config::bar::bar_config::{DEFAULT_HEIGHT, FontConfig};
use alpheus_surface::keys::key::Key;
use std::borrow::Cow;

/// Renders `l` in `b`, every row as wide as the box less its ring.
pub(in crate::view) fn render_checked(l: &Launcher, b: &BoxLayout) -> Boxed {
    let rows = render(l, b);
    for (i, r) in rows.rows.iter().enumerate() {
        assert_eq!(r.width(), b.columns - 2, "row {i} of {}", snapshot(&rows));
    }
    rows
}

/// `render_checked` with the overlay's rows written over the rows at their slots, as the text of
/// the panel reads: its snapshots and text helpers see the card where it is drawn.
pub(in crate::view) fn draw_in(l: &Launcher, b: &BoxLayout) -> Boxed {
    let mut rows = render_checked(l, b);
    for (slot, line) in std::mem::take(&mut rows.overlay) {
        for (x, c) in line.cells().iter().enumerate().filter(|(_, c)| c.ch != ' ' || c.style != Style::NORMAL) {
            let x = u16::try_from(x).unwrap();
            if c.ch == alpheus_bar::layout::grid::cell::CONT {
                continue;
            }
            rows.rows[slot].write(x, x + 2, &c.ch.to_string(), c.style);
        }
    }
    rows
}

/// An eighth every drawn row of the panel covers, whatever its nudge (-4 to 3): a test that clicks
/// a cell of the panel presses it there.
pub(in crate::view) const MID: u8 = 3;

/// The row's top, in eighths of a row from the box's first row, as the painter places it.
fn top8(rows: &Boxed, row: usize) -> i32 {
    row as i32 * EIGHTHS + i32::from(rows.rows[row].nudge())
}

/// The search field's chip: the first shape of the panel.
fn field_chip(rows: &Boxed) -> Shape {
    *rows.shapes.iter().find(|s| matches!(s.kind, ShapeKind::Ringed(Tint::Pill)) && s.row == 0).expect("the search field's chip")
}

/// The blank between the field's bottom and the row at `row`'s top, in rows.
fn gap_under_field(rows: &Boxed, row: usize) -> f32 {
    let f = field_chip(rows);
    (top8(rows, row) - ((f.row + usize::from(f.rows)) as i32 * EIGHTHS + i32::from(f.nudge.1))) as f32 / EIGHTHS as f32
}

#[test]
fn the_tabs_sit_half_a_row_under_the_field() {
    let (l, b) = panel_box("");
    let rows = draw_in(&l, &b);
    let tab = rows.shapes.iter().find(|s| matches!(s.kind, ShapeKind::Ringed(Tint::AccentContainer)) && s.row == 2).expect("the open tab");
    assert_eq!(rows.rows[0].nudge(), 0, "the field stays");
    assert_eq!(tab.nudge, (-4, -4), "{}", snapshot_with_shapes(&rows));
    let gap = gap_under_field(&rows, tab.row);
    assert!((0.4..=0.6).contains(&gap), "{gap} rows between the field and the tabs");
}

#[test]
fn without_tabs_the_line_sits_half_a_row_under_the_field() {
    let (l, b) = panel_box("");
    // A box that collapses its tab row (one mode): a line shorter.
    let b = BoxLayout { tabs: false, rows: b.rows - 1, ..b };
    let rows = panel::render(&l, &b);
    let line = rows.separators[0];
    assert_eq!(line, 2, "the line under the blank row");
    assert_eq!(rows.rows[line].nudge(), -4);
    let gap = gap_under_field(&rows, line);
    assert!((0.4..=0.6).contains(&gap), "{gap} rows between the field and the line");
}

/// The launcher's modes are not the Super+X panel: no row, shape or overlay moves.
#[test]
fn the_launcher_s_modes_keep_every_nudge_at_zero() {
    let b = launcher_layout(232, 49, true);
    let mut modes = vec![launcher()];
    let mut apps = launcher();
    apps.key(Key::Tab);
    modes.push(apps);
    let mut prefixed = launcher();
    typed(&mut prefixed, "$ ls");
    modes.push(prefixed);
    for l in &modes {
        let rows = render(l, &b);
        assert!(rows.overlay.is_empty());
        assert!(rows.rows.iter().all(|r| r.nudge() == 0), "a row moved");
        assert!(rows.shapes.iter().all(|s| s.nudge == (0, 0)), "a shape moved");
        assert!(!rows.shapes.is_empty(), "something was drawn");
    }
}

/// A letter runs exactly the tools whose capsule is drawn: the model's window and the view's agree.
#[test]
fn a_letter_reaches_only_the_tools_drawn() {
    let mut seen = 0;
    for (columns, output_rows, end) in [(232, 49, false), (232, 49, true), (160, 40, true), (120, 37, true), (232, 30, true)] {
        let (mut l, _) = panel_box(PINNED);
        let b = tools_layout(columns, output_rows, panel_room(columns, output_rows));
        fit(&mut l, &b);
        if end {
            l.key(Key::End);
        }
        let rows = draw_in(&l, &b);
        let reached: Vec<char> =
            ('a'..='z').filter(|&c| l.tools().unwrap().letter(c, l.top, (!l.results.is_empty()).then_some(l.selected)).is_some()).collect();
        // A tool listed twice (pinned, then in its category) shows its letter twice and runs once.
        let mut drawn: Vec<char> =
            capsules(&rows).iter().filter_map(|c| rows.rows[c.row].text().chars().nth(usize::from(c.col) + 1)).collect();
        drawn.sort_unstable();
        drawn.dedup();
        assert_eq!(reached, drawn, "{columns}x{output_rows} end {end}: {}", snapshot_with_shapes(&rows));
        seen += reached.len();
    }
    assert!(seen > 0, "some letters were drawn");
}

/// The tiles of the list pane (not the card's), top to bottom.
fn list_tiles(rows: &Boxed) -> Vec<Shape> {
    let c = card(rows).col;
    let mut t: Vec<Shape> = tiles(rows).into_iter().filter(|t| t.col < c).copied().collect();
    t.sort_by_key(|t| t.row);
    t
}

/// The pixels between the end of the first row's two lines and the start of the second, in eighths
/// of a row.
fn blank_between(rows: &Boxed, above: &Shape, below: &Shape) -> i32 {
    top8(rows, below.row) - (top8(rows, above.row + 1) + EIGHTHS)
}

#[test]
fn consecutive_tools_are_a_gap_apart() {
    let (mut l, b) = panel_box("");
    // A category's own tab: tools only, no label between them.
    l.key(Key::Tab);
    let rows = draw_in(&l, &b);
    let tools = list_tiles(&rows);
    assert!(tools.len() >= 3, "{}", snapshot_with_shapes(&rows));
    for pair in tools.windows(2) {
        let gap = blank_between(&rows, &pair[0], &pair[1]);
        // Between a quarter and half a row (the spec), whichever the constant is.
        assert!((2..=4).contains(&gap) && gap == ITEM_GAP as i32, "{gap} eighths: {}", snapshot_with_shapes(&rows));
    }
}

#[test]
/// A section label right under a tool is a gap below it, like a tool under a tool; the tool under
/// the label follows it closely.
fn a_label_after_a_tool_is_a_gap_apart() {
    // The pinned tools, then the first category's label under them.
    let (l, b) = panel_box(PINNED);
    let rows = draw_in(&l, &b);
    let tools = list_tiles(&rows);
    let card_col = card(&rows).col;
    let labels: Vec<usize> =
        (0..rows.rows.len()).filter(|&y| rows.rows[y].text().chars().take(usize::from(card_col)).any(|c| c == '●')).collect();
    let mut between = 0;
    for y in labels {
        let (above, below) = (tools.iter().rev().find(|t| t.row < y), tools.iter().find(|t| t.row > y));
        if let Some(above) = above {
            assert_eq!(
                top8(&rows, y),
                top8(&rows, above.row + 1) + EIGHTHS + ITEM_GAP as i32,
                "label {y} under its tool: {}",
                snapshot_with_shapes(&rows)
            );
            between += 1;
        }
        if let Some(below) = below {
            assert_eq!(top8(&rows, below.row), top8(&rows, y) + EIGHTHS, "label {y} over its tool: {}", snapshot_with_shapes(&rows));
        }
    }
    assert!(between > 0, "a label under a tool: {}", snapshot_with_shapes(&rows));
}

/// One-line rows (a level's choices) are not two-line tools: no gap between them.
#[test]
fn one_line_rows_keep_no_gap() {
    let b = tools_layout(232, 49, panel_room(232, 49));
    let item = |name: &'static str| {
        SheetRow::Item(Item {
            tile: None,
            name: Cow::Borrowed(name),
            name_style: Style::NORMAL,
            marks: &[],
            description: None,
            path: false,
            tall: false,
            trail: Trail::default(),
        })
    };
    let sheet = Sheet {
        look: Look::Panel,
        field: Field { text: "", placeholder: "".into(), keys: &[], crumb: None, masked: false },
        tabs: vec![Cow::Borrowed("All")],
        open_tab: Some(0),
        rows: vec![item("first"), item("second"), item("third")],
        first: 0,
        selected: None,
        follow: None,
        top: 0,
        card: None,
        hints: &[],
        letter_hints: None,
        message: None,
        empty: "",
    };
    let rows = panel::render_sheet(&sheet, &b);
    let at: Vec<usize> =
        ["first", "second", "third"].iter().map(|n| rows.rows.iter().position(|r| r.text().contains(n)).unwrap()).collect();
    assert_eq!(top8(&rows, at[1]) - top8(&rows, at[0]), EIGHTHS, "{}", snapshot(&rows));
    assert_eq!(top8(&rows, at[2]) - top8(&rows, at[1]), EIGHTHS);
}

#[test]
fn the_planned_box_is_thirty_rows() {
    let b = tools_layout(232, 49, panel_room(232, 49));
    assert_eq!(b.rows, panel::chrome_rows(true) + panel::PANE_ROWS, "the planned 30-row box");
}

/// The card's own rows keep the half-row lift and one row apart whatever the list's gaps do.
#[test]
fn the_card_s_lines_stay_evenly_spaced() {
    let (mut l, b) = panel_box("");
    l.key(Key::End);
    let rows = panel::render(&l, &b);
    assert!(rows.overlay.len() >= 4, "the card's lines: {}", snapshot_with_shapes(&rows));
    assert!(rows.overlay.iter().all(|(_, g)| g.nudge() == -4), "every card line one lift up");
    assert!(rows.overlay.windows(2).all(|w| w[0].0 < w[1].0), "in order, one row each");
    let c = *card(&rows);
    assert!(
        rows.rows[c.row..c.row + usize::from(c.rows)].iter().all(|r| r
            .text()
            .chars()
            .skip(usize::from(c.col))
            .take(usize::from(c.width))
            .all(|ch| ch == ' ')),
        "the main rows hold none of the card's text: {}",
        snapshot_with_shapes(&rows)
    );
    let name = l.tools().unwrap().catalog.entries[l.tools().unwrap().panel().unwrap().tools().last().unwrap()].name.clone();
    assert!(rows.overlay.iter().any(|(_, g)| g.text().contains(name.as_str())), "the selected tool's title");
}

/// Nothing of the list pane is drawn under the footer's line.
#[test]
fn no_ink_under_the_footer_s_line() {
    let (mut fonts, _) = alpheus_paint::fonts::Fonts::load(&FontConfig::default(), DEFAULT_HEIGHT).expect("a monospace font (nix develop)");
    let roles = Roles::default();
    for scale in [1, 2] {
        let (mut l, b) = panel_box("");
        l.key(Key::End);
        let rows = panel::render(&l, &b);
        let line = *rows.separators.last().expect("the footer's line");
        let (px, w, _, frame) = painted(&mut fonts, &l, &b, scale, &roles);
        let rh = DEFAULT_HEIGHT * scale as u32;
        let top = frame.top + line as u32 * rh + (rh - frame.stroke) / 2 + frame.stroke;
        let end = frame.top + (line as u32 + 1) * rh;
        assert!(end > top);
        for y in top..end {
            for x in frame.side..w - frame.side {
                assert_eq!(px[(y * w + x) as usize], roles.popup_bg, "ink at ({x}, {y}) under the footer's line, scale {scale}");
            }
        }
    }
}

// --- a click lands on the row drawn under it ---

/// The press at eighth `y8` of the box (post-ring coordinates, from its first row's top) and
/// column `col` (post-ring), as `hit_cell` hands it to `view::hit`.
fn click(l: &Launcher, b: &BoxLayout, col: u16, y8: i32) -> Option<Click> {
    let (row, eighth) = (y8.div_euclid(EIGHTHS) + 1, y8.rem_euclid(EIGHTHS));
    hit(l, b, col + 1, u16::try_from(row).unwrap(), u8::try_from(eighth).unwrap())
}

#[test]
fn a_click_in_a_gap_hits_nothing() {
    let (mut l, b) = panel_box("");
    l.key(Key::Tab);
    let rows = draw_in(&l, &b);
    let tools = list_tiles(&rows);
    for pair in tools.windows(2) {
        let (from, to) = (top8(&rows, pair[0].row + 1) + EIGHTHS, top8(&rows, pair[1].row));
        assert!(to > from, "a gap to click in");
        for y8 in from..to {
            assert_eq!(click(&l, &b, 5, y8), Some(Click::Inside), "eighth {y8} of the gap above row {}", pair[1].row);
        }
        assert!(matches!(click(&l, &b, 5, to), Some(Click::Result(_))), "the tool's first eighth");
        assert!(matches!(click(&l, &b, 5, from - 1), Some(Click::Result(_))), "the tool above's last eighth");
    }
}

#[test]
fn a_click_on_the_lower_half_of_a_tab_hits_it() {
    let (l, b) = panel_box("");
    let rows = draw_in(&l, &b);
    let tab = *rows.shapes.iter().find(|s| matches!(s.kind, ShapeKind::Ringed(Tint::AccentContainer)) && s.row == 2).expect("the open tab");
    let top = top8(&rows, tab.row);
    let col = tab.col + 2;
    for y8 in top..top + EIGHTHS {
        assert_eq!(click(&l, &b, col, y8), Some(Click::Tab(0)), "eighth {} of the tab row (drawn from {top})", y8 - top);
    }
    assert_ne!(click(&l, &b, col, top - 1), Some(Click::Tab(0)), "just above the tab");
    assert_ne!(click(&l, &b, col, top + EIGHTHS), Some(Click::Tab(0)), "just under the tab");
}

#[test]
fn a_chip_is_hit_on_its_nudged_row() {
    let (mut l, b) = panel_box("");
    typed(&mut l, "/sh");
    let rows = draw_in(&l, &b);
    let c = card(&rows).col;
    let chips: Vec<&Shape> = rows
        .shapes
        .iter()
        .filter(|s| {
            s.row > 2
                && s.row + 2 < rows.rows.len()
                && s.col < c
                && s.width > 3
                && matches!(s.kind, ShapeKind::Chip(Tint::Pill | Tint::AccentContainer))
        })
        .collect();
    assert!(chips.len() >= 5, "the duration chips: {}", snapshot_with_shapes(&rows));
    assert!(chips.iter().any(|c| rows.rows[c.row].nudge() != 0), "a chips' row drawn off its grid row");
    for chip in chips {
        let top = top8(&rows, chip.row);
        for y8 in top..top + EIGHTHS {
            let got = click(&l, &b, chip.col + 1, y8);
            assert!(matches!(got, Some(Click::Chip(..))), "{got:?} on eighth {} of the chip's row", y8 - top);
        }
        assert!(!matches!(click(&l, &b, chip.col + 1, top + EIGHTHS), Some(Click::Chip(..))), "just under the chips' row");
        assert!(!matches!(click(&l, &b, chip.col + 1, top - 1), Some(Click::Chip(..))), "just above the chips' row");
    }
}

/// The first and the last physical pixel row of every drawn tool, turned back into a press by
/// `hit_cell`, name the tool: at scale 1 (odd pixel arithmetic) and 2, home and scrolled to its end.
#[test]
fn every_drawn_tool_is_hit_where_it_is_painted() {
    use crate::view::box_layout::layout_size;
    use crate::view::click::hit_cell;
    use crate::view::render::box_frame;
    use alpheus_surface::paint::shapes::row_y;
    let (mut fonts, _) = alpheus_paint::fonts::Fonts::load(&FontConfig::default(), DEFAULT_HEIGHT).expect("a monospace font (nix develop)");
    for scale in [1_i32, 2] {
        for end in [false, true] {
            let (mut l, b) = panel_box("");
            if end {
                l.key(Key::End);
            }
            let rows = render_checked(&l, &b);
            let e = scale as u32;
            let (advance, rh) = (fonts.advance(scale), DEFAULT_HEIGHT * e);
            let frame = box_frame(&mut fonts, scale, &l);
            let size = layout_size(&b, advance, rh, scale, &frame);
            let cells = (b.columns - 2, b.rows - 2);
            let fitted = frame.fitted(cells, advance, rh, (size.0 * e, size.1 * e));
            let press = |y: u32| {
                let (c, r, eighth) = hit_cell((20.0, f64::from(y) / f64::from(e) + 0.01), scale, advance, rh, &frame, &b, size)?;
                hit(&l, &b, c, r, eighth)
            };
            let tools = list_tiles(&rows);
            assert!(tools.len() >= 4, "scale {scale}, end {end}: {}", snapshot_with_shapes(&rows));
            let band = rows.shapes.iter().find(|s| s.kind == ShapeKind::Band).expect("the selected tool");
            let first = match press(row_y(fitted.top, tools[0].row, tools[0].nudge.0, rh)) {
                Some(Click::Result(n)) => n,
                other => panic!("scale {scale}, end {end}: the first tool's first pixel row hit {other:?}"),
            };
            for (k, t) in tools.iter().enumerate() {
                let (y0, y1) = (row_y(fitted.top, t.row, t.nudge.0, rh), row_y(fitted.top, t.row + 2, t.nudge.1, rh));
                let want = Some(Click::Result(first + k));
                assert_eq!((press(y0), press(y1 - 1)), (want, want), "scale {scale}, end {end}: tool {k}'s first and last pixel rows");
                assert_ne!(press(y0 - 1), want, "scale {scale}, end {end}: just above tool {k}");
                assert_ne!(press(y1), want, "scale {scale}, end {end}: just under tool {k}");
                if t.row == band.row {
                    assert_eq!(want, Some(Click::Result(l.selected)), "the selected tool");
                }
            }
        }
    }
}

/// The leftmost pixel of content (neither the surface nor a line) in the pixel rows `ys`.
fn leftmost_ink(
    px: &[alpheus_common::theme::rgb::Rgb],
    w: u32,
    from: u32,
    ys: std::ops::Range<u32>,
    skip: &[alpheus_common::theme::rgb::Rgb],
) -> u32 {
    ys.filter_map(|y| (from..w).find(|&x| !skip.contains(&px[(y * w + x) as usize]))).min().expect("some ink")
}

/// The list starts where the field starts: the leftmost ink of a section label and of a tile
/// outside the band (the dot, the ring) is at the field chip's left pixel, in both themes at both
/// scales.
#[test]
fn the_list_starts_where_the_field_starts() {
    use alpheus_common::theme::presets::preset;
    let (mut fonts, _) = alpheus_paint::fonts::Fonts::load(&FontConfig::default(), DEFAULT_HEIGHT).expect("a monospace font (nix develop)");
    for roles in [preset("ink").expect("ink").dark, Roles::default()] {
        let (bg, line) = (roles.popup_bg, roles.border_over(roles.popup_bg));
        for scale in [1i32, 2] {
            let (l, b) = panel_box(PINNED);
            let (px, w, _, frame) = painted(&mut fonts, &l, &b, scale, &roles);
            let rows = render_checked(&l, &b);
            let rh = (DEFAULT_HEIGHT as i32 * scale) as u32;
            let span = |row: usize, n: usize, nudge: i16| -> std::ops::Range<u32> {
                let top = (row as i32 * EIGHTHS + i32::from(nudge)) * rh as i32 / EIGHTHS;
                let top = top as u32 + frame.top;
                top..top + n as u32 * rh
            };
            let skip = [bg, line];
            // The frame's own stroke is `line`; the shadow-free surface is `bg`.
            let f = field_chip(&rows);
            let field = leftmost_ink(&px, w, frame.stroke, span(f.row, 1, f.nudge.0), &skip);
            // An unselected tile's ring (the selected row has the band at the margin).
            let t = list_tiles(&rows)[1];
            let tile = leftmost_ink(&px, w, frame.stroke, span(t.row, 2, t.nudge.0), &skip);
            let label_row = (0..rows.rows.len()).find(|&r| rows.rows[r].text().contains("PINNED")).expect("the pinned label");
            let label = leftmost_ink(&px, w, frame.stroke, span(label_row, 1, rows.rows[label_row].nudge()), &skip);
            for (what, x) in [("tile", tile), ("label dot", label)] {
                assert!(x.abs_diff(field) <= 1, "scale {scale}: the {what} starts at {x} px, the field at {field}");
            }
        }
    }
}

/// Pinned and recent have a dot like a category, dim, and their words start at the same column.
#[test]
fn pinned_and_recent_start_at_the_categories_label_column() {
    let history =
        alpheus_launcher_kit::usage::history::History::parse("100\t1\ttool:builtin:emoji\n300\t1\ttool:builtin:timer\n", 200, 1_000);
    let (l, b) = panel_box_with(PINNED, history);
    let rows = draw_in(&l, &b);
    let column = |word: &str| {
        let r = rows.rows.iter().find(|r| r.text().contains(word)).unwrap_or_else(|| panic!("{word}: {}", snapshot(&rows)));
        let at = r.text().find(word).unwrap();
        let at = r.text()[..at].chars().count();
        (at, r.cells()[at - 2])
    };
    let (category, _) = column("QUICK SETTINGS");
    for (word, what) in [("PINNED", "pinned"), ("RECENT", "recent")] {
        let (at, dot) = column(word);
        assert_eq!((dot.ch, dot.style.fg), ('●', Tint::FgDim), "the {what} dot");
        assert_eq!(at, category, "{what}: {}", snapshot(&rows));
    }
}

// --- square tiles, the card's title beside its tile ---

/// A card of `title` and one dim line, with a tile, drawn by `draw_card` in `rows` rows of a
/// 60-column grid from row 1, its card across columns 10..50.
fn drawn_card(look: Look, title: &str, rows: usize) -> (Vec<Grid>, Vec<Shape>) {
    use crate::view::sheet::card::Card;
    let card = Card {
        tile: Some(Tile { glyph: 'x', fallback: 'x', tint: Tint::Fg }),
        title: Cow::Owned(title.to_string()),
        lines: vec![(Cow::Borrowed("Network · built-in"), Style::MUTED)],
        path: None,
        description: Some("What it does."),
        whole: false,
        actions: Vec::new(),
        picked: None,
        tail: None,
    };
    let mut grid: Vec<Grid> = (0..rows + 2).map(|_| Grid::empty(60)).collect();
    let mut shapes = Vec::new();
    panel::draw_card(&card, look, (10, 50), (1, rows), (&mut grid, 0), &mut shapes);
    (grid, shapes)
}

/// The text of row `y` of `grid` from column `from`, trimmed.
fn text_from(grid: &[Grid], y: usize, from: usize) -> String {
    grid[y].text().chars().skip(from).collect::<String>().trim().to_string()
}

#[test]
fn a_panel_tile_is_four_cells_by_two_rows() {
    let (l, b) = panel_box(PINNED);
    let rows = draw_in(&l, &b);
    let list = list_tiles(&rows);
    assert!(list.len() >= 3, "{}", snapshot_with_shapes(&rows));
    assert!(list.iter().all(|t| (t.width, t.rows) == (4, 2)), "{}", snapshot_with_shapes(&rows));
    let c = card(&rows).col;
    let card_tile = tiles(&rows).into_iter().find(|t| t.col > c).expect("the card's tile");
    assert_eq!((card_tile.width, card_tile.rows), (4, 2), "the card's tile follows");
    // The launcher's modes keep the three-cell tile.
    let mut apps = launcher();
    typed(&mut apps, "a");
    let rows = render(&apps, &launcher_layout(100, 40, true));
    assert!(!tiles(&rows).is_empty() && tiles(&rows).iter().all(|t| t.width == 3), "{}", snapshot_with_shapes(&rows));
}

#[test]
fn the_name_column_moves_with_the_tile() {
    let (l, b) = panel_box(PINNED);
    let rows = draw_in(&l, &b);
    let t = list_tiles(&rows)[1];
    let at = usize::from(t.col) + 5;
    let name = rows.rows[t.row].text();
    assert!(name.chars().nth(at).is_some_and(|c| c != ' ') && name.chars().nth(at - 1) == Some(' '), "{}", snapshot(&rows));
    let desc = rows.rows[t.row + 1].text();
    assert!(desc.chars().nth(at).is_some_and(|c| c != ' ') && desc.chars().nth(at - 1) == Some(' '), "{}", snapshot(&rows));
}

#[test]
fn the_card_s_title_sits_on_the_tile_s_rows() {
    let (grid, shapes) = drawn_card(Look::Panel, "Night light", 12);
    let tile = shapes.iter().find(|s| s.kind == ShapeKind::Tile).expect("the card's tile");
    assert_eq!((tile.row, tile.col, tile.width), (1, 11, 4), "under the card's top, inset two");
    assert_eq!(text_from(&grid, 2, 17), "Night light");
    assert_eq!(grid[2].cells()[17].style, Style::BOLD);
    assert_eq!(text_from(&grid, 3, 17), "Network · built-in");
    assert_eq!(grid[3].cells()[17].style, Style::MUTED);
    assert_eq!(text_from(&grid, 4, 12), "", "one blank row");
    assert_eq!(text_from(&grid, 5, 12), "What it does.", "then the description");
}

#[test]
fn a_long_name_is_cut_beside_the_tile() {
    let (grid, _) = drawn_card(Look::Panel, &"W".repeat(60), 12);
    let name = text_from(&grid, 2, 17);
    assert!(name.ends_with('…') && text_width(&name) <= 31, "cut at the card's padding: {name:?}");
    assert_eq!(text_from(&grid, 2, 48), "", "nothing under the card's right padding");
}

#[test]
fn a_short_card_draws_nothing_under_its_bottom() {
    // Rows 1..=4: the bottom row (4) stays blank, the tile (rows 2 and 3) fits.
    let (grid, shapes) = drawn_card(Look::Panel, "Night light", 4);
    assert!(shapes.iter().all(|s| s.row + usize::from(s.rows) <= 5), "{shapes:?}");
    for y in 4..grid.len() {
        assert_eq!(text_from(&grid, y, 0), "", "row {y}");
    }
    assert_eq!(text_from(&grid, 3, 17), "Network · built-in");
    // No room for the tile: no tile, nothing past the bottom.
    let (grid, shapes) = drawn_card(Look::Panel, "Night light", 3);
    assert!(shapes.iter().all(|s| s.kind != ShapeKind::Tile));
    for y in 3..grid.len() {
        assert_eq!(text_from(&grid, y, 0), "", "row {y}");
    }
}

#[test]
fn a_launcher_card_keeps_its_stacked_layout() {
    let (grid, shapes) = drawn_card(Look::Classic, "Night light", 12);
    let tile = shapes.iter().find(|s| s.kind == ShapeKind::Tile).expect("the tile");
    assert_eq!((tile.row, tile.col, tile.width), (1, 11, 3));
    assert_eq!(text_from(&grid, 4, 12), "Night light", "the title right under the tile");
    assert_eq!(text_from(&grid, 5, 12), "Network · built-in");
}

/// The physical pixel columns and rows of `s`'s chip (before its inset) in a panel painted at
/// `scale`, as the painter places them.
fn chip_px(
    fonts: &alpheus_paint::fonts::Fonts,
    frame: &alpheus_paint::border::frame::Frame,
    s: &Shape,
    scale: i32,
) -> ((u32, u32), (u32, u32)) {
    let rh = (DEFAULT_HEIGHT as i32 * scale) as u32;
    let y = |row: usize, nudge: i16| ((row as i32 * EIGHTHS + i32::from(nudge)) * rh as i32 / EIGHTHS) as u32 + frame.top;
    let (col, cols) = (usize::from(s.col), usize::from(s.width));
    ((frame.side + fonts.edge(col), frame.side + fonts.edge(col + cols)), (y(s.row, s.nudge.0), y(s.row + usize::from(s.rows), s.nudge.1)))
}

/// The panel's field and each of its tabs have the tiles' ring: a pixel of it on the chip's
/// vertical middle stands out of the surface beside it (>= 1.5, WCAG's floor for a graphic), in
/// Ink and the default theme at both scales.
#[test]
fn the_field_and_each_tab_have_a_ring() {
    use alpheus_bar::widgets::boxed::ShapeKind;
    use alpheus_common::theme::contrast::ratio;
    use alpheus_common::theme::presets::preset;
    let (mut fonts, _) = alpheus_paint::fonts::Fonts::load(&FontConfig::default(), DEFAULT_HEIGHT).expect("a monospace font (nix develop)");
    for (theme, roles) in [("ink", preset("ink").expect("ink").dark), ("default", Roles::default())] {
        for scale in [1i32, 2] {
            let (l, b) = panel_box(PINNED);
            let (px, w, _, frame) = painted_with(&mut fonts, &l, &b, scale, &roles, false);
            let rows = render_checked(&l, &b);
            let ringed: Vec<&Shape> = rows.shapes.iter().filter(|s| matches!(s.kind, ShapeKind::Ringed(_))).collect();
            assert!(ringed.len() >= 3, "the field and the tabs: {}", snapshot_with_shapes(&rows));
            for s in ringed {
                let ((x0, _), (y0, y1)) = chip_px(&fonts, &frame, s, scale);
                let cy = y0.midpoint(y1);
                let (ring, around) = (px[(cy * w + x0) as usize], px[(cy * w + x0 - 2) as usize]);
                assert!(
                    ratio(ring, around) >= 1.5,
                    "{theme}, scale {scale}, {:?} at col {}: ring {ring:?} on {around:?}: {:.2}",
                    s.kind,
                    s.col,
                    ratio(ring, around)
                );
            }
        }
    }
}

/// The Keybindings level's field and tabs have the tiles' ring too: each is a `Ringed` pill whose
/// ring pixel stands out of the surface beside it (>= 1.5), in Ink and the default theme at both scales.
#[test]
fn the_keybindings_field_and_tabs_have_a_ring() {
    use super::render::{binds_panel, three_groups};
    use alpheus_bar::widgets::boxed::ShapeKind;
    use alpheus_common::theme::contrast::ratio;
    use alpheus_common::theme::presets::preset;
    let (mut fonts, _) = alpheus_paint::fonts::Fonts::load(&FontConfig::default(), DEFAULT_HEIGHT).expect("a monospace font (nix develop)");
    for (theme, roles) in [("ink", preset("ink").expect("ink").dark), ("default", Roles::default())] {
        for scale in [1i32, 2] {
            let (l, b) = binds_panel(three_groups());
            let (px, w, _, frame) = painted_with(&mut fonts, &l, &b, scale, &roles, false);
            let rows = render_checked(&l, &b);
            let tabs: Vec<&Shape> = rows.shapes.iter().filter(|s| s.row > 1 && matches!(s.kind, ShapeKind::Ringed(_))).collect();
            assert_eq!(tabs.len(), 4, "All and the three groups: {}", snapshot_with_shapes(&rows));
            let field: Vec<&Shape> = rows.shapes.iter().filter(|s| s.row == 0 && matches!(s.kind, ShapeKind::Ringed(_))).collect();
            assert_eq!(field.len(), 1, "the search field: {}", snapshot_with_shapes(&rows));
            assert!(
                rows.shapes.iter().any(|s| s.row == 0 && matches!(s.kind, ShapeKind::Key(_))),
                "its capsules are keys: {}",
                snapshot_with_shapes(&rows)
            );
            for s in tabs.into_iter().chain(field) {
                let ((x0, _), (y0, y1)) = chip_px(&fonts, &frame, s, scale);
                let cy = y0.midpoint(y1);
                let (ring, around) = (px[(cy * w + x0) as usize], px[(cy * w + x0 - 2) as usize]);
                assert!(ratio(ring, around) >= 1.5, "{theme}, scale {scale}, col {}: ring {ring:?} on {around:?}", s.col);
            }
        }
    }
}

/// The field's ring runs unbroken past the `Super` `X` capsules: at every pixel column under
/// them, the chip's top and bottom pixel rows are the ring's colour, as beside them.
#[test]
fn the_field_s_ring_is_unbroken_past_its_capsules() {
    use alpheus_bar::widgets::boxed::ShapeKind;
    use alpheus_common::theme::presets::preset;
    use alpheus_paint::border::frame::CHIP_INSET;
    let (mut fonts, _) = alpheus_paint::fonts::Fonts::load(&FontConfig::default(), DEFAULT_HEIGHT).expect("a monospace font (nix develop)");
    for (theme, roles) in [("ink", preset("ink").expect("ink").dark), ("default", Roles::default())] {
        for scale in [1i32, 2] {
            let (l, b) = panel_box("");
            let (px, w, _, frame) = painted_with(&mut fonts, &l, &b, scale, &roles, false);
            let rows = render_checked(&l, &b);
            let field = field_chip(&rows);
            let keys: Vec<&Shape> = rows.shapes.iter().filter(|s| matches!(s.kind, ShapeKind::Key(_))).collect();
            assert_eq!(keys.len(), 2, "Super and X: {}", snapshot_with_shapes(&rows));
            let ((fx, _), (y0, y1)) = chip_px(&fonts, &frame, &field, scale);
            let inset = CHIP_INSET * scale as u32;
            let (top, bottom) = (y0 + inset, y1 - inset - 1);
            // The ring where no capsule is: a plain stretch of the field.
            let (ring_top, ring_bottom) = (px[(top * w + fx + 40) as usize], px[(bottom * w + fx + 40) as usize]);
            assert_ne!(ring_top, roles.popup_bg, "{theme}: the field has a ring");
            for k in keys {
                let ((k0, k1), _) = chip_px(&fonts, &frame, k, scale);
                for x in k0..k1 {
                    assert_eq!(px[(top * w + x) as usize], ring_top, "{theme}, scale {scale}: the top ring at x {x}");
                    assert_eq!(px[(bottom * w + x) as usize], ring_bottom, "{theme}, scale {scale}: the bottom ring at x {x}");
                }
            }
        }
    }
}

/// A key's text stays inside its capsule: in the key's columns, every row outside the capsule's
/// fill is the same painted with and without text (the `p` of `Super` does not hang below it),
/// in Ink and the default theme at both scales.
#[test]
fn the_field_s_key_capsules_hold_their_descenders() {
    use alpheus_bar::widgets::boxed::ShapeKind;
    use alpheus_common::theme::presets::preset;
    let (mut fonts, _) = alpheus_paint::fonts::Fonts::load(&FontConfig::default(), DEFAULT_HEIGHT).expect("a monospace font (nix develop)");
    for (theme, roles) in [("ink", preset("ink").expect("ink").dark), ("default", Roles::default())] {
        for scale in [1i32, 2] {
            let (l, b) = panel_box("");
            let (plain, w, _, frame) = painted_with(&mut fonts, &l, &b, scale, &roles, false);
            let (texted, ..) = painted(&mut fonts, &l, &b, scale, &roles);
            let rows = render_checked(&l, &b);
            let field = field_chip(&rows);
            let ((_, _), (y0, y1)) = chip_px(&fonts, &frame, &field, scale);
            for k in rows.shapes.iter().filter(|s| matches!(s.kind, ShapeKind::Key(_))) {
                let ((k0, k1), _) = chip_px(&fonts, &frame, k, scale);
                let at = |px: &[alpheus_common::theme::rgb::Rgb], x: u32, y: u32| px[(y * w + x) as usize];
                // The capsule's fill, read from its middle without text.
                let (mx, my) = (k0.midpoint(k1), y0.midpoint(y1));
                let fill = at(&plain, mx, my);
                for y in y0..y1 {
                    if at(&plain, mx, y) == fill {
                        continue;
                    }
                    for x in k0..k1 {
                        assert_eq!(at(&texted, x, y), at(&plain, x, y), "{theme}, scale {scale}: ink outside the key's fill at ({x}, {y})");
                    }
                }
            }
        }
    }
}

/// Outside the panel's look the field, its keys and the tabs stay plain chips.
#[test]
fn under_the_classic_look_the_field_and_tabs_stay_chips() {
    use alpheus_bar::widgets::boxed::ShapeKind;
    let (_, b) = panel_box("");
    let names = [Cow::Borrowed("All"), Cow::Borrowed("Net")];
    let mut shapes = Vec::new();
    let mut g = blank(&b);
    let keys: &[&str] = &["Super", "X"];
    let f = Field { text: "", placeholder: "".into(), keys, crumb: None, masked: false };
    panel::field(&b, &mut g, &mut shapes, 1, &f, Look::Classic);
    panel::tab_strip(&names, 0, &b, &mut g, &mut shapes, (3, Look::Classic));
    assert!(shapes.len() >= 5 && shapes.iter().all(|s| matches!(s.kind, ShapeKind::Chip(_))), "{shapes:?}");
}

#[test]
fn a_placeholder_is_cut_after_its_last_whole_item() {
    use crate::view::panel::cut_at_item;
    assert_eq!(cut_at_item("a · bb · ccc", 99), "a · bb · ccc");
    assert_eq!(cut_at_item("a · bb · ccc", 12), "a · bb · ccc");
    assert_eq!(cut_at_item("a · bb · ccc", 11), "a · bb");
    assert_eq!(cut_at_item("a · bb · ccc", 6), "a · bb");
    assert_eq!(cut_at_item("a · bb · ccc", 5), "a");
    assert_eq!(cut_at_item("a · bb · ccc", 0), "");
    assert_eq!(cut_at_item("type to filter the processes", 10), "type to filter the processes", "one item is left to the clip");
}

/// A dim tool: its name muted, its reason as its second line, in place of its description.
#[test]
fn a_dim_tool_is_muted_and_says_why() {
    use crate::tools::catalog::context::Context;
    let (mut l, b) =
        panel_box_under("", alpheus_launcher_kit::usage::history::History::empty(200), &Context { wallpaper: false, ..every_builtin() });
    typed(&mut l, "wallpaper");
    let drawn = render_checked(&l, &b);
    let at = drawn.rows.iter().position(|r| r.text().contains(" Wallpaper ")).expect("the row");
    let name = drawn.rows[at].text().find(" Wallpaper ").unwrap();
    let styles = drawn.rows[at].styles();
    let style_of_name = styles.chars().nth(drawn.rows[at].text()[..name + 1].chars().count()).unwrap();
    assert_eq!(style_of_name, Style::MUTED.code(), "the name muted:\n{}\n{}", drawn.rows[at].text(), styles);
    assert!(drawn.rows[at + 1].text().contains("set a folder · Settings"), "{}", snapshot(&drawn));
}
