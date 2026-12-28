//! Tests of the switches' coalescing: no `App`, no surface.

use super::FrameBatch;

#[test]
fn the_panel_is_drawn_once_for_the_answers_of_a_batch() {
    let mut batch = FrameBatch::default();
    let asked = (0..16).filter(|_| batch.changed()).count();
    assert_eq!(asked, 1, "one frame callback for sixteen answers");
    assert!(batch.frame(), "the frame draws them");
    assert!(!batch.frame(), "and nothing is left");
}

#[test]
fn an_answer_after_the_frame_asks_another() {
    let mut batch = FrameBatch::default();
    assert!(batch.changed());
    assert!(batch.frame());
    assert!(batch.changed(), "the last frame is over");
    assert!(batch.frame());
}

#[test]
fn a_draw_for_another_reason_leaves_the_frame_nothing_to_do() {
    let mut batch = FrameBatch::default();
    assert!(batch.changed());
    batch.drawn(); // a key press redrew the box first
    assert!(!batch.frame(), "already on screen");
}
