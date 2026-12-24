use super::super::night::ramp::{ramp_entry, whitepoint};
use super::*;
use std::io::Read;

/// The three tables (red, green, blue) of `size` entries, built whole: what the chunked writer must equal.
fn fill_ramp(size: u32, kelvin: u16) -> Vec<u16> {
    let mut out = Vec::with_capacity(3 * size as usize);
    for channel in whitepoint(kelvin) {
        out.extend((0..size).map(|i| ramp_entry(i, size, channel)));
    }
    out
}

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

fn data(kelvin: u16) -> ControlData {
    ControlData::new(Arc::new(AtomicU16::new(kelvin)))
}

#[test]
fn a_table_is_asked_for_only_when_it_can_be_written() {
    let d = data(4000);
    assert_eq!(d.table(), None, "the size is not known yet");
    assert_eq!(d.size_arrived(256), Some((256, 4000)), "the size arrives: the ramp in force at once");
    assert_eq!(d.size_arrived(1), None);
    assert_eq!(d.size_arrived(MAX_SIZE + 1), None);
    assert_eq!(d.size_arrived(MAX_SIZE), Some((MAX_SIZE, 4000)));
    d.kelvin.store(6500, Ordering::Relaxed);
    assert_eq!(d.table(), None, "by day nothing is written");
    d.kelvin.store(4000, Ordering::Relaxed);
    d.dead.store(true, Ordering::Relaxed);
    assert_eq!(d.table(), None, "a failed control is never written");
    assert_eq!(data(6500).size_arrived(256), None);
}

#[test]
fn the_size_event_writes_the_table() {
    // The `GammaSize` arm is the one place a new output's ramp is written; it must ask `size_arrived`
    // and put what it gives.
    let src = include_str!("mod.rs");
    let arm = &src[src.find("Event::GammaSize").expect("the arm")..];
    let arm = &arm[..arm.find("Event::Failed").expect("the next arm")];
    assert!(arm.contains("data.size_arrived(size)") && arm.contains("put(proxy, table)"), "{arm}");
}

#[test]
fn the_same_temperature_is_not_written_again() {
    assert!(rewrites(4000, 4100));
    assert!(!rewrites(4100, 4100));
    assert!(!rewrites(4100, 6500), "the day destroys the controls, it writes nothing");
}

#[test]
fn a_failed_control_whose_output_goes_is_not_in_use() {
    // `failed` comes before the output's removal: the state follows the control, not a latch.
    let failed = [data(4000)];
    failed[0].dead.store(true, Ordering::Relaxed);
    assert!(all_dead(failed.iter()), "while it lives, in use");
    assert!(!all_dead(std::iter::empty()), "gone with its output: not in use");
    assert!(!all_dead([data(4000)].iter()), "a healthy control is not");
}

#[test]
fn one_failed_output_among_live_ones_is_skipped_not_in_use() {
    // A virtual or DisplayLink output refuses the control: the others keep the light.
    let mixed = [data(4000), data(4000)];
    mixed[1].dead.store(true, Ordering::Relaxed);
    assert!(!all_dead(mixed.iter()), "one live control: the night light still works");
    mixed[0].dead.store(true, Ordering::Relaxed);
    assert!(all_dead(mixed.iter()), "every control asked for failed: in use");
}

#[test]
fn a_long_ramp_crosses_the_buffer_whole() {
    for size in [255, 256, 257, 1000] {
        let mut f = ramp_file(size, 4000).unwrap();
        let mut bytes = Vec::new();
        f.read_to_end(&mut bytes).unwrap();
        let got: Vec<u16> = bytes.chunks(2).map(|b| u16::from_ne_bytes([b[0], b[1]])).collect();
        assert_eq!(got, fill_ramp(size, 4000), "{size}");
    }
}
