//! The marks' tests.

use crate::text::marks::{Mark, line_around, mark_of};

#[test]
fn marks_need_their_space() {
    assert_eq!(mark_of("# title"), Mark::Heading);
    assert_eq!(mark_of("#tag"), Mark::Plain);
    assert_eq!(mark_of("/etc/fstab"), Mark::Plain);
    assert_eq!(mark_of("/ note"), Mark::Comment);
    assert_eq!(mark_of("// note"), Mark::Comment);
    assert_eq!(mark_of("! urgent"), Mark::Alert);
    assert_eq!(mark_of("   ! indented"), Mark::Alert);
    assert_eq!(mark_of("#"), Mark::Plain);
    assert_eq!(mark_of(""), Mark::Plain);
}

#[test]
fn a_box_then_a_mark_and_the_tick_wins() {
    assert_eq!(mark_of("[ ] ! call the garage"), Mark::Alert);
    assert_eq!(mark_of("[x] ! call the garage"), Mark::Done);
    assert_eq!(mark_of("[X] done"), Mark::Done);
    assert_eq!(mark_of("[ ] plain"), Mark::Plain);
    assert_eq!(mark_of("[x]no space"), Mark::Plain);
}

#[test]
fn line_around_finds_the_logical_line() {
    let t = "ab\ncd\n";
    assert_eq!(line_around(t, 0), 0..2);
    assert_eq!(line_around(t, 2), 0..2);
    assert_eq!(line_around(t, 4), 3..5);
    assert_eq!(line_around(t, 6), 6..6);
    assert_eq!(line_around(t, 99), 6..6);
    assert_eq!(line_around("", 0), 0..0);
}
