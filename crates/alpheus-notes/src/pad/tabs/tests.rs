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

const L12: &str = "abcdefghijkl";

/// Tabs named `names` (files 1.. in order), the one at `current` showing.
fn named(names: &[&str], current: usize) -> Tabs {
    let numbers: Vec<u8> = (1..=names.len() as u8).collect();
    let mut t = Tabs::listed(&numbers, Some(current as u8 + 1));
    for (i, name) in names.iter().enumerate() {
        t.refresh(i, name.to_string(), false);
    }
    t
}

fn span(tab: usize, column: u16, text: &str, look: Look) -> Span {
    Span { tab, column, text: text.to_string(), look }
}

fn spans(row: Row) -> Vec<Span> {
    match row {
        Row::Tabs(s) => s,
        other => panic!("not a tab row: {other:?}"),
    }
}

#[test]
fn fit_step_one_at_46() {
    let t = named(&["courses", "todo", "new"], 0);
    assert_eq!(
        spans(fit(&t, "courses", 46)),
        [
            span(0, 0, "1 ", Look::Current),
            span(0, 2, "courses", Look::Current),
            span(1, 11, "2 ", Look::Other),
            span(1, 13, "todo", Look::Other),
            span(2, 19, "3 ", Look::Other),
            span(2, 21, "new", Look::Other),
        ]
    );
}

#[test]
fn fit_step_three_at_38() {
    let t = named(&[L12; 9], 0);
    let s = spans(fit(&t, L12, 38));
    assert_eq!(s[0], span(0, 0, "1 ", Look::Current));
    assert_eq!(s[1], span(0, 2, L12, Look::Current));
    assert_eq!(s[2], span(1, 16, "2", Look::Other));
    assert_eq!(s[3], span(2, 19, "3", Look::Other));
    assert_eq!(s[9], span(8, 37, "9", Look::Other));
    assert_eq!(s.len(), 10);
}

#[test]
fn fit_step_two_at_30() {
    let t = named(&[L12; 3], 1);
    let s = spans(fit(&t, L12, 30));
    let at = |i: usize| (s[i].column, s[i].text.as_str());
    assert_eq!([at(0), at(1)], [(0, "1 "), (2, "abc…")]);
    assert_eq!([at(2), at(3)], [(8, "2 "), (10, L12)]);
    assert_eq!([at(4), at(5)], [(24, "3 "), (26, "abc…")]);
}

#[test]
fn fit_step_four_at_20() {
    let t = named(&[L12; 9], 2);
    assert_eq!(fit(&t, L12, 20), Row::Narrow("3/9 abcdefghijkl".to_string()));
    assert_eq!(fit(&t, L12, 10), Row::Narrow("3/9 abcde…".to_string()));
}

#[test]
fn the_current_tab_is_always_named() {
    let t = named(&[L12; 9], 4);
    for room in [46, 38, 30, 20] {
        let shown = match fit(&t, L12, room) {
            Row::Tabs(s) => s.iter().any(|x| x.tab == 4 && x.text == L12),
            Row::Narrow(s) => s.contains(L12),
            Row::Title => false,
        };
        assert!(shown, "room {room}");
    }
}

#[test]
fn one_tab_is_the_title() {
    assert_eq!(fit(&Tabs::single(), "courses", 46), Row::Title);
}

#[test]
fn a_read_only_name_is_warn() {
    let mut t = named(&["courses", "x", "todo"], 0);
    t.refresh(1, READ_ONLY_NAME.to_string(), true);
    let s = spans(fit(&t, "courses", 46));
    assert_eq!(s[2], span(1, 11, "2 ", Look::Other));
    assert_eq!(s[3].look, Look::Warn);
    assert_eq!(s[3].text, READ_ONLY_NAME);
}

#[test]
fn a_click_hits_the_tab_under_it() {
    let t = named(&["courses", "todo", "new"], 0);
    let s = spans(fit(&t, "courses", 46));
    for (column, want) in [(0, Some(0)), (8, Some(0)), (9, None), (10, None), (11, Some(1)), (24, None)] {
        assert_eq!(tab_at(&s, column), want, "column {column}");
    }
}

#[test]
fn the_others_names_never_go_below_three_cells() {
    // Cut to 3 the row is 35 wide: too wide for 34, so the others fall back to their digits.
    let t = named(&[L12; 4], 0);
    let s = spans(fit(&t, L12, 34));
    assert!(s.iter().filter(|x| x.tab != 0).all(|x| x.text.len() == 1), "{s:?}");
}
