use super::*;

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
fn name_of_takes_the_first_non_blank_line() {
    assert_eq!(name_of("\n  \nCourses\nlait"), "Courses");
    assert_eq!(name_of("   todo"), "todo");
}

#[test]
fn name_of_skips_one_mark_or_box() {
    for start in ["# Courses", "// Courses", "/ Courses", "! Courses", "[ ] Courses", "[x] Courses", "[X] Courses", "  # Courses"] {
        assert_eq!(name_of(start), "Courses", "{start}");
    }
    assert_eq!(name_of("# # x"), "# x");
    assert_eq!(name_of("#tag"), "#tag");
    assert_eq!(name_of("[ ]\nlait"), "lait");
}

#[test]
fn name_of_cuts_at_twelve_cells() {
    assert_eq!(name_of("abcdefghijklmnop"), "abcdefghijk…");
    assert_eq!(name_of("日本語のメモ帳です"), "日本語のメ…");
    assert_eq!(name_of(&"a".repeat(256)), "aaaaaaaaaaa…");
}

#[test]
fn name_of_is_new_on_nothing() {
    for start in ["", "  \n \n", "[ ] ", "#"] {
        assert_eq!(name_of(start), "new", "{start:?}");
    }
}

#[test]
fn nine_files_and_no_tenth() {
    assert_eq!(file_of(1), Some("notes.txt"));
    assert_eq!(file_of(2), Some("notes-2.txt"));
    assert_eq!(file_of(9), Some("notes-9.txt"));
    assert_eq!(file_of(0), None);
    assert_eq!(file_of(10), None);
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
