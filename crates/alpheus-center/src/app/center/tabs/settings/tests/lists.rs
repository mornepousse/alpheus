//! Tests of the list helpers: what an entry is, and how a row moves.

use crate::app::center::tabs::settings::lists::{appended, entries, moved, replaced, words_value};
use alpheus_common::settings::keys::key;

fn strings(v: &[&str]) -> Vec<String> {
    v.iter().map(|s| s.to_string()).collect()
}

#[test]
fn a_fixed_list_shows_the_words_on_first_in_their_order() {
    let k = key("resources.show").unwrap();
    let e = entries(k, "[\"net\", \"cpu\"]");
    let text: Vec<(&str, bool)> = e.iter().map(|e| (e.text.as_str(), e.on)).collect();
    assert_eq!(&text[..3], [("net", true), ("cpu", true), ("memory", false)]);
    assert_eq!(e.len(), 6, "every word of the table is there once");
    // A word the table does not offer, and a repeated one, are not shown.
    assert_eq!(entries(k, "[\"cpu\", \"cpu\", \"nope\"]").len(), 6);
}

#[test]
fn moved_swaps_with_the_neighbour_and_stops_at_the_ends() {
    let v = strings(&["a", "b", "c"]);
    assert_eq!(moved(&v, 1, true), Some((strings(&["b", "a", "c"]), 0)));
    assert_eq!(moved(&v, 1, false), Some((strings(&["a", "c", "b"]), 2)));
    assert_eq!(moved(&v, 0, true), None);
    assert_eq!(moved(&v, 2, false), None);
    assert_eq!(moved(&v, 7, true), None, "a position past the list");
    assert_eq!(moved(&[], 0, false), None);
}

#[test]
fn words_value_keeps_the_order_and_drops_a_word_the_table_lacks() {
    let all = ["a", "b", "c"];
    assert_eq!(words_value(&all, &strings(&["c", "a"])), "[\"c\", \"a\"]");
    assert_eq!(words_value(&all, &strings(&["c", "z"])), "[\"c\"]");
    assert_eq!(words_value(&all, &[]), "[]");
}

#[test]
fn a_replaced_or_added_string_is_quoted() {
    assert_eq!(replaced("[\"a\", \"b\"]", 1, "c\"d".into()), "[\"a\", \"c\\\"d\"]");
    assert_eq!(appended("[]", "x".into()), "[\"x\"]");
}
