//! The ring and the latest reading: what is kept, in what order, and its size.

use crate::resources::history::History;
use crate::resources::readings::Resources;
use crate::resources::sample::Sample;

#[test]
fn the_ring_keeps_the_last_sixty_and_push_reports_last_only() {
    let mut r = Resources::default();
    for i in 0..70u8 {
        r.push(Sample { cpu: Some(i), ..Sample::default() });
    }
    assert_eq!(r.history.len(), 60);
    let cpus: Vec<u8> = r.history.iter().map(|s| s.cpu.unwrap()).collect();
    assert_eq!(cpus, (10..70).collect::<Vec<u8>>(), "oldest first");
    let s = Sample { cpu: Some(5), ..Sample::default() };
    assert!(r.push(s));
    assert!(!r.push(s), "the same reading again");
    assert_eq!(r.history.len(), 60);
    assert_eq!(r.history.iter().last(), Some(&s), "the newest last");
    let mut r = Resources::default();
    r.push(Sample::default());
    assert_eq!(r.history.iter().last(), Some(&Sample::default()), "an all-None sample is stored");
    assert_eq!(r.history.len(), 1);
    assert!(!r.history.is_empty());
}

#[test]
fn a_partial_ring_iterates_what_was_pushed() {
    let mut h = History::default();
    assert!(h.is_empty());
    for i in 0..5u8 {
        h.push(Sample { cpu: Some(i), ..Sample::default() });
    }
    let cpus: Vec<u8> = h.iter().map(|s| s.cpu.unwrap()).collect();
    assert_eq!(cpus, vec![0, 1, 2, 3, 4]);
}

#[test]
fn the_history_stays_small() {
    assert!(size_of::<History>() <= 4 * 1024, "{}", size_of::<History>());
}
