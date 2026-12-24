//! The tab list's tests.

use crate::tabs::files::MAX_TABS;
use crate::tabs::list::Tabs;
use crate::tabs::name::{NEW_NAME, READ_ONLY_NAME};

/// A tab list holding `numbers`; the numbers in `read_only` are refused files.
fn tabs(numbers: &[u8], read_only: &[u8]) -> Tabs {
    let mut t = Tabs::listed(numbers, None);
    for (i, n) in numbers.iter().enumerate() {
        if read_only.contains(n) {
            t.refresh(i, READ_ONLY_NAME.to_string(), true);
        }
    }
    t
}

fn numbers(t: &Tabs) -> Vec<u8> {
    t.list().iter().map(|tab| tab.number).collect()
}

#[test]
fn listing_counts_positions_not_numbers() {
    let t = Tabs::listed(&[1, 3, 7], Some(7));
    assert_eq!(numbers(&t), [1, 3, 7]);
    assert_eq!(t.current(), 2);
    assert_eq!(t.current_number(), 7);
    let t = Tabs::listed(&[3], None);
    assert_eq!((numbers(&t), t.current()), (vec![1, 3], 0));
    assert_eq!(numbers(&Tabs::listed(&[1, 1, 12, 2], None)), [1, 2]);
    assert_eq!(Tabs::listed(&[1, 2, 3, 4, 5, 6, 7, 8, 9, 9], None).list().len(), MAX_TABS);
    assert_eq!(Tabs::listed(&[1, 2], Some(5)).current(), 0, "a wanted number that is not a tab");
    assert_eq!(numbers(&Tabs::single()), [1]);
}

#[test]
fn next_and_prev_wrap() {
    let mut t = tabs(&[1, 2, 3], &[]);
    assert_eq!((t.next(), t.prev()), (1, 2));
    t.select(2);
    assert_eq!((t.next(), t.prev()), (0, 1));
    t.select(9);
    assert_eq!(t.current(), 2, "out of range ignored");
    assert_eq!((Tabs::single().next(), Tabs::single().prev()), (0, 0));
}

#[test]
fn jump_beyond_the_count_is_none() {
    let t = tabs(&[1, 2, 3], &[]);
    assert_eq!(t.jump(1), Some(0));
    assert_eq!(t.jump(3), Some(2));
    assert_eq!(t.jump(4), None);
    assert_eq!(t.jump(9), None);
    assert_eq!(t.jump(0), None);
}

#[test]
fn new_number_after_the_last_then_a_hole() {
    assert_eq!(tabs(&[1, 2], &[]).new_number(), Some(3));
    assert_eq!(tabs(&[1, 3], &[]).new_number(), Some(4));
    let mut t = tabs(&[1, 2, 9], &[]);
    assert_eq!(t.new_number(), Some(3));
    assert_eq!(t.insert(3), 2);
    assert_eq!(numbers(&t), [1, 2, 3, 9]);
    assert_eq!(t.list().get(2).map(|tab| tab.name.as_str()), Some(NEW_NAME));
    assert_eq!(tabs(&[1, 2, 3, 4, 5, 6, 7, 8, 9], &[]).new_number(), None);
}

#[test]
fn an_insert_keeps_the_current_tab() {
    let mut t = Tabs::listed(&[1, 2, 9], Some(9));
    t.insert(3);
    assert_eq!(t.current_number(), 9);
}

#[test]
fn close_plan_goes_down_in_order() {
    assert_eq!(tabs(&[1, 2, 3], &[]).close_plan(0), [(2, 1), (3, 2)]);
    assert_eq!(tabs(&[1, 2, 3, 5], &[]).close_plan(1), [(3, 2), (5, 3)]);
    assert!(tabs(&[1, 2, 3], &[]).close_plan(2).is_empty());
}

#[test]
fn a_read_only_tab_is_never_in_the_plan() {
    assert!(tabs(&[1, 2, 3, 4], &[3]).close_plan(1).is_empty());
    assert!(tabs(&[1, 2, 3], &[2]).close_plan(0).is_empty());
    // The walk goes on past a refused tab: 5 takes the number just after it.
    assert_eq!(tabs(&[1, 2, 3, 5], &[3]).close_plan(0), [(2, 1), (5, 4)]);
}

#[test]
fn remove_keeps_a_tab_and_picks_the_next() {
    let mut t = tabs(&[1, 2, 3], &[]);
    t.remove(1);
    assert_eq!((numbers(&t), t.current()), (vec![1, 3], 1));
    t.remove(1);
    assert_eq!((numbers(&t), t.current()), (vec![1], 0));
    t.remove(0);
    assert_eq!(numbers(&t), [1], "the only tab stays");
}

#[test]
fn renumbered_changes_one_number() {
    let mut t = tabs(&[1, 2, 3], &[]);
    t.remove(0);
    t.renumbered(2, 1);
    t.renumbered(3, 2);
    assert_eq!(numbers(&t), [1, 2]);
}
