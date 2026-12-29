//! The tab name's tests.

use crate::tabs::name::name_of;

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
