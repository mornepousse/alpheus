use super::*;
use std::io::Read;

#[test]
fn a_new_output_gets_the_ramp_in_force() {
    let mut c = Controls::new();
    assert_eq!(c.apply(4000), vec![], "no output yet, nothing to hold");
    assert_eq!(c.added(7), Some(Step::Create(7)), "plugged in at night: the ramp at once");
    let mut day = Controls::new();
    assert_eq!(day.added(7), None, "by day no control is held");
    assert_eq!(day.apply(6500), vec![]);
}

#[test]
fn a_control_is_created_once_and_destroyed_with_the_day() {
    let mut c = Controls::new();
    c.added(1);
    c.added(2);
    assert_eq!(c.apply(4000), vec![Step::Create(1), Step::Create(2)]);
    assert_eq!(c.apply(5000), vec![], "a step of the ramp reuses the controls");
    assert_eq!(c.added(2), None, "the same output twice is one");
    assert_eq!(c.apply(6500), vec![Step::Destroy(1), Step::Destroy(2)], "day restores the compositor's ramp");
    assert_eq!(c.apply(6500), vec![]);
    assert_eq!(c.apply(4000), vec![Step::Create(1), Step::Create(2)]);
}

#[test]
fn an_output_that_goes_takes_its_control_with_it() {
    let mut c = Controls::new();
    c.added(1);
    c.apply(4000);
    assert_eq!(c.removed(1), Some(Step::Destroy(1)));
    assert_eq!(c.removed(1), None);
    assert_eq!(c.apply(4100), vec![], "forgotten");
    let mut day = Controls::new();
    day.added(1);
    assert_eq!(day.removed(1), None, "nothing held by day");
}

#[test]
fn the_outputs_are_bounded() {
    let mut c = Controls::new();
    c.apply(4000);
    let held = (0..100).filter_map(|id| c.added(id)).count();
    assert_eq!(held, MAX_OUTPUTS);
}

#[test]
fn the_ramp_goes_to_a_file_of_native_u16() {
    let mut f = ramp_file(4, 6500).unwrap();
    let mut bytes = Vec::new();
    f.read_to_end(&mut bytes).unwrap();
    assert_eq!(bytes.len(), 3 * 4 * 2);
    let first: Vec<u16> = bytes.chunks(2).map(|b| u16::from_ne_bytes([b[0], b[1]])).collect();
    assert_eq!(first, fill_ramp(4, 6500), "from the start of the file");
}
