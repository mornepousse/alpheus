//! The Super+X panel's spacing: the half row under the search field, the gap between tools, the
//! card's own rows, and a click on the row drawn under the pointer. The panel's pieces and
//! text are `tests.rs`'.

use super::tests::{PINNED, capsules, draw_in, launcher, panel_box, snapshot_with_shapes, typed};
use super::*;
use crate::keys::Key;
use crate::list::EIGHTHS;

/// The row's top, in eighths of a row from the box's first row, as the painter places it.
fn top8(rows: &Boxed, row: usize) -> i32 {
    row as i32 * EIGHTHS + i32::from(rows.rows[row].nudge())
}

/// The search field's chip: the first shape of the panel.
fn field_chip(rows: &Boxed) -> Shape {
    *rows.shapes.iter().find(|s| matches!(s.kind, ShapeKind::Chip(Tint::Pill)) && s.row == 0).expect("the search field's chip")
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
    let tab = rows.shapes.iter().find(|s| matches!(s.kind, ShapeKind::Chip(Tint::AccentContainer)) && s.row == 2).expect("the open tab");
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
    let (mut l, b) = panel_box(PINNED);
    fit(&mut l, &b);
    let mut seen = 0;
    for end in [false, true] {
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
        assert_eq!(reached, drawn, "end {end}: {}", snapshot_with_shapes(&rows));
        seen += reached.len();
    }
    assert!(seen > 0, "some letters were drawn");
}
