//! Tests of the selection arithmetic.

use super::super::list::*;

#[test]
fn step_skips_unselectable_rows_and_never_wraps() {
    // 0 a, 1 separator, 2 disabled, 3 b, 4 c, 5 separator
    let ok = |i: usize| matches!(i, 0 | 3 | 4);
    assert_eq!(step(0, 1, 6, ok), 3, "over the separator and the disabled entry");
    assert_eq!(step(3, -1, 6, ok), 0, "and back");
    assert_eq!(step(4, 1, 6, ok), 4, "the last selectable: no wrap to the top");
    assert_eq!(step(0, -1, 6, ok), 0, "the first: no wrap to the bottom");
    assert_eq!(step(0, 100, 6, ok), 4, "End: the last selectable, not the trailing separator");
    assert_eq!(step(4, -100, 6, ok), 0, "Home");
    assert_eq!(step(0, 2, 6, ok), 3, "a page landing on the disabled entry goes on to the next");
    let all = |_: usize| true;
    assert_eq!(step(2, 3, 10, all), 5, "the launcher: every row selectable, a plain clamp");
    assert_eq!(step(8, 3, 10, all), 9);
    assert_eq!(step(1, -3, 10, all), 0);
}

#[test]
fn step_stays_when_nothing_selectable_that_way() {
    let ok = |i: usize| i == 2;
    assert_eq!(step(2, 1, 5, ok), 2, "nothing selectable below");
    assert_eq!(step(2, -1, 5, ok), 2, "nothing selectable above");
    assert_eq!(step(0, 1, 0, ok), 0, "an empty list");
    assert_eq!(step(3, 0, 5, ok), 3, "no move");
    assert_eq!(first_selectable(5, ok), Some(2));
    assert_eq!(last_selectable(5, ok), Some(2));
    assert_eq!(first_selectable(5, |_| false), None, "a menu of separators only");
    assert_eq!(last_selectable(0, |_| true), None);
}

#[test]
fn keep_visible_never_leaves_blank_rows() {
    assert_eq!(keep_visible(0, 0, 3, 10), 0);
    assert_eq!(keep_visible(5, 0, 3, 10), 3, "scrolled just enough to show it");
    assert_eq!(keep_visible(1, 3, 3, 10), 1, "back up");
    assert_eq!(keep_visible(9, 0, 3, 10), 7, "the last row at the bottom");
    assert_eq!(keep_visible(8, 9, 3, 10), 7, "a top past the end comes back: no blank row below");
    assert_eq!(keep_visible(4, 0, 10, 5), 0, "everything fits: never scrolled");
    assert_eq!(keep_visible(0, 4, 0, 5), 0, "no rows: treated as one");
}
