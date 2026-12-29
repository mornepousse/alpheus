//! Tests of the do-not-disturb state file's text.

use crate::dnd::file::*;

#[test]
fn saved_forms_round_trip() {
    assert_eq!(saved_text(Saved::On), "");
    assert_eq!(saved_text(Saved::Until(1800)), "until 1800\n");
    assert_eq!(saved_text(Saved::Sharing), "sharing\n");
    for s in [Saved::On, Saved::Until(1800), Saved::Sharing, Saved::Until(u64::MAX)] {
        assert_eq!(parse_saved(&saved_text(s)), s);
    }
    assert_eq!(parse_saved("garbage"), Saved::On);
    assert_eq!(parse_saved("until x"), Saved::On);
    assert_eq!(parse_saved("until "), Saved::On);
    assert_eq!(parse_saved("until 99999999999999999999999"), Saved::On, "past u64: unreadable, so on");
    assert_eq!(parse_saved("  sharing \n"), Saved::Sharing, "trimmed");
}

#[test]
fn an_end_with_a_sign_or_no_space_after_until_is_unreadable() {
    assert_eq!(parse_saved("until +5"), Saved::On, "a sign is not a digit");
    assert_eq!(parse_saved("until5"), Saved::On, "the word is followed by a space");
    assert_eq!(parse_saved("until 5"), Saved::Until(5));
}
