use crate::wayland::app::surface::damage::{Damage, damage};
use alpheus_bar::layout::grid::Grid;
use alpheus_bar::layout::grid::style::Style;
use alpheus_common::theme::settings::style::BarStyle;

const COLUMNS: u16 = 80;
/// Ten physical px a cell: the edge of column `c` is `10 * c`.
const ADVANCE: f32 = 10.0;
const SIZE: (u32, u32) = (800, 30);

fn row(text: &[(u16, &str)]) -> Grid {
    let mut grid = Grid::empty(COLUMNS);
    for (col, s) in text {
        grid.write(*col, COLUMNS, s, Style::NORMAL);
    }
    grid
}

fn flat(before: &Grid, after: &Grid) -> Damage {
    damage(BarStyle::Flat, Some(before), after, ADVANCE, SIZE, true)
}

#[test]
fn identical_grids_damage_nothing() {
    let g = row(&[(5, "ab")]);
    assert_eq!(flat(&g, &g.clone()), Damage::Nothing);
}

#[test]
fn one_changed_column_damages_its_column_and_one_cell_each_side() {
    let before = row(&[(20, "a")]);
    let after = row(&[(20, "b")]);
    // Column 20 is [200, 210); a glyph may reach into the next cell, so one cell of margin.
    assert_eq!(flat(&before, &after), Damage::Spans(vec![(190, 30)]));
}

#[test]
fn two_far_columns_damage_two_spans() {
    let before = row(&[(5, "a"), (30, "x")]);
    let after = row(&[(5, "b"), (30, "y")]);
    assert_eq!(flat(&before, &after), Damage::Spans(vec![(40, 30), (290, 30)]));
}

#[test]
fn adjacent_columns_merge_into_one_span() {
    let before = row(&[(10, "ab")]);
    let after = row(&[(10, "cd")]);
    assert_eq!(flat(&before, &after), Damage::Spans(vec![(90, 40)]));
}

#[test]
fn spans_a_cell_apart_merge_but_not_three() {
    let two = flat(&row(&[(10, "a"), (14, "a")]), &row(&[(10, "b"), (14, "b")]));
    assert_eq!(two, Damage::Spans(vec![(90, 70)]));
    let wide = flat(&row(&[(10, "a"), (16, "a")]), &row(&[(10, "b"), (16, "b")]));
    assert_eq!(wide, Damage::Spans(vec![(90, 30), (150, 30)]));
}

#[test]
fn the_margin_stops_at_the_grid_s_ends() {
    let first = flat(&row(&[(0, "a")]), &row(&[(0, "b")]));
    assert_eq!(first, Damage::Spans(vec![(0, 20)]));
    let last = flat(&row(&[(79, "a")]), &row(&[(79, "b")]));
    assert_eq!(last, Damage::Spans(vec![(780, 20)]));
}

#[test]
fn a_changed_style_alone_is_damage() {
    let before = row(&[(8, "a")]);
    let mut after = Grid::empty(COLUMNS);
    after.write(8, COLUMNS, "a", Style::ACTIVE);
    assert_eq!(flat(&before, &after), Damage::Spans(vec![(70, 30)]));
}

#[test]
fn too_many_spans_become_one_bounding_span() {
    let at: Vec<(u16, &str)> = (0..9).map(|i| (i * 8, "a")).collect();
    let moved: Vec<(u16, &str)> = (0..9).map(|i| (i * 8, "b")).collect();
    // Nine spans, past the cap of eight: from the first cell to the end of the last span.
    assert_eq!(flat(&row(&at), &row(&moved)), Damage::Spans(vec![(0, 660)]));
}

#[test]
fn the_default_calm_is_damaged_in_parts() {
    let (before, after) = (row(&[(20, "a")]), row(&[(20, "b")]));
    assert_eq!(damage(BarStyle::Calm, Some(&before), &after, ADVANCE, SIZE, true), Damage::Spans(vec![(190, 30)]));
}

#[test]
fn every_style_but_flat_and_calm_damages_everything() {
    let before = row(&[(20, "a")]);
    let after = row(&[(20, "b")]);
    for style in BarStyle::ALL.into_iter().filter(|s| !matches!(s, BarStyle::Flat | BarStyle::Calm)) {
        assert_eq!(damage(style, Some(&before), &after, ADVANCE, SIZE, true), Damage::Full, "{style:?}");
    }
}

#[test]
fn a_first_frame_damages_everything() {
    assert_eq!(damage(BarStyle::Flat, None, &row(&[(1, "a")]), ADVANCE, SIZE, true), Damage::Full);
}

#[test]
fn a_buffer_of_another_size_damages_everything() {
    let before = row(&[(20, "a")]);
    let after = row(&[(20, "b")]);
    assert_eq!(damage(BarStyle::Flat, Some(&before), &after, ADVANCE, SIZE, false), Damage::Full);
}

#[test]
fn a_grid_of_another_width_damages_everything() {
    let before = Grid::empty(COLUMNS - 1);
    assert_eq!(flat(&before, &row(&[(20, "b")])), Damage::Full);
}

#[test]
fn a_change_of_blocks_or_split_damages_everything() {
    let before = row(&[(20, "a")]);
    let mut after = before.clone();
    after.set_split(10);
    assert_eq!(flat(&before, &after), Damage::Full);
    let mut centred = before.clone();
    centred.set_centred();
    assert_eq!(flat(&before, &centred), Damage::Full);
}
