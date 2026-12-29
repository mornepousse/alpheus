//! Tests of the polkit card's labels, against the literal words: editing a label turns them red.

use crate::card::labels::{TITLE, keys};

const BASE_KEYS: &str = "⏎ Authenticate  Esc Cancel";

#[test]
fn the_title_is_unchanged() {
    assert_eq!(TITLE, "\u{f023} Authentication required");
}

#[test]
fn tab_is_offered_with_several_users_only() {
    assert_eq!(keys(1), BASE_KEYS);
    assert_eq!(keys(2), "⏎ Authenticate  Esc Cancel  Tab User");
    assert_eq!(keys(3), keys(2));
}
