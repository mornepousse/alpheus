//! Tests of the users' row: scrolled to the chosen name, cut with an ellipsis, never wider than the card.

use super::support::{TITLE, field, keys_for, span, text, width};
use crate::card::body::Body;
use crate::card::span::Span;
use crate::card::tone::Tone;
use crate::card::view::{COLUMNS, View, rows};
use crate::input::field::shown::Shown;

fn users_of(names: &[&str], chosen: usize) -> Vec<Span> {
    let users: Vec<String> = names.iter().map(|s| s.to_string()).collect();
    let keys = keys_for(&users);
    let r = rows(
        &View {
            title: TITLE,
            message: "m",
            users: &users,
            chosen,
            notice: None,
            body: Body::Field(field("", Shown::Dots(0))),
            keys: &keys,
        },
        COLUMNS,
    );
    r[2].iter().map(|s| span(&s.text, s.tone)).collect()
}

#[test]
fn users_row_scrolls_to_the_last_chosen_with_an_ellipsis_on_the_left() {
    let names: Vec<String> = (0..12).map(|i| format!("user-number-{i}")).collect();
    let refs: Vec<&str> = names.iter().map(String::as_str).collect();
    let row = users_of(&refs, 11);
    assert!(width(&row) <= COLUMNS as usize - 2);
    assert!(text(&row).starts_with('…'));
    assert!(!text(&row).ends_with('…'));
    assert!(row.contains(&span("[user-number-11]", Tone::Selected)));
}

#[test]
fn users_row_scrolls_to_a_middle_chosen_with_both_sides_cut() {
    let names: Vec<String> = (0..12).map(|i| format!("user-number-{i}")).collect();
    let refs: Vec<&str> = names.iter().map(String::as_str).collect();
    let row = users_of(&refs, 6);
    assert!(width(&row) <= COLUMNS as usize - 2);
    assert!(text(&row).starts_with('…') && text(&row).ends_with('…'));
    assert!(row.contains(&span("[user-number-6]", Tone::Selected)));
}

#[test]
fn users_row_chosen_first_cuts_only_the_right() {
    let row = users_of(&["a-long-name-one", "a-long-name-two", "a-long-name-three", "a-long-name-four"], 0);
    assert!(text(&row).starts_with("[a-long-name-one]"));
    assert!(text(&row).ends_with('…'));
    assert!(width(&row) <= COLUMNS as usize - 2);
}

#[test]
fn users_row_with_wide_names_never_passes_the_card() {
    let names: Vec<String> = (0..10).map(|i| format!("漢字漢字漢字{i}")).collect();
    let refs: Vec<&str> = names.iter().map(String::as_str).collect();
    for chosen in 0..10 {
        let row = users_of(&refs, chosen);
        assert!(width(&row) <= COLUMNS as usize - 2, "{}", text(&row));
        assert!(text(&row).contains(&format!("[漢字漢字漢字{chosen}]")));
    }
}

#[test]
fn a_single_name_wider_than_the_row_is_cut_with_an_ellipsis() {
    let row = users_of(&[&"n".repeat(100), "other"], 0);
    assert!(width(&row) <= COLUMNS as usize - 2);
    assert!(text(&row).ends_with('…'));
    assert!(text(&row).starts_with("[n"));
}
