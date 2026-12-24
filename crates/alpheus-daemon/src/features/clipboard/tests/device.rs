//! The tests of the data-control device's owner.

use crate::features::clipboard::device::{ClipMove, clipboard_move, read_deadline, refinish};
use alpheus_launcher_kit::clipboard::offer::READ_DEADLINE;
use std::time::Instant;

#[test]
fn a_finished_device_is_remade_once_until_a_seat_event() {
    let mut refinished = false;
    assert!(refinish(&mut refinished), "the first finish re-attaches");
    assert!(!refinish(&mut refinished), "a second one with no seat event in between does not");
    refinished = false; // what `follow` does
    assert!(refinish(&mut refinished));
}

#[test]
fn the_deadline_exists_only_while_reading() {
    let t = Instant::now();
    assert_eq!(read_deadline(None), None);
    assert_eq!(read_deadline(Some(t)), Some(t + READ_DEADLINE));
}

#[test]
fn clipboard_off_drops_clipboard_app_and_its_history() {
    assert_eq!(clipboard_move(true, false), ClipMove::Drop, "the device, the manager and the history go");
    assert_eq!(clipboard_move(false, false), ClipMove::Keep, "nothing bound, nothing to free");
    assert_eq!(clipboard_move(true, true), ClipMove::Keep);
}

#[test]
fn clipboard_on_binds_the_clipboard_protocol_with_an_empty_history() {
    assert_eq!(clipboard_move(false, true), ClipMove::Bind);
}
