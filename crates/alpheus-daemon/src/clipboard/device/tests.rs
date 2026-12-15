use super::*;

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
