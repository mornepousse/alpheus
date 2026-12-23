//! Tests of the wipe of a card's rows.

#[test]
fn the_rows_of_a_draw_are_wiped() {
    use crate::card::span::{Span, wipe_rows};
    use crate::card::tone::Tone;
    let mut rows = vec![vec![Span { text: "Password  hunter2".into(), tone: Tone::Text }]];
    let ptr = rows[0][0].text.as_ptr();
    wipe_rows(&mut rows);
    assert_eq!(rows[0][0].text.as_ptr(), ptr);
    assert!(rows[0][0].text.bytes().all(|b| b == 0));
}
