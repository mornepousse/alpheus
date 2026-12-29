//! The tests of the head: its identity and its conversion to the shared model.

use super::support::{dock, head, m, sixty, want};
use crate::model::head::to_output;

#[test]
fn identity_prefers_make_model_serial() {
    assert_eq!(sixty().identity(), "Acme P24 S1");
    let mut h = sixty();
    h.serial.clear();
    assert_eq!(h.identity(), "Acme P24");
    h.make.clear();
    assert_eq!(h.identity(), "P24");
}

#[test]
fn identity_falls_back_to_description() {
    let mut h = sixty();
    h.make.clear();
    h.model.clear();
    assert_eq!(h.identity(), "Acme Panel DP-1 (via cable)");
}

#[test]
fn a_current_mode_above_the_cap_still_shows_as_active() {
    let mut h = dock();
    h.current = Some(0);
    let out = to_output(&h);
    assert_eq!(out.active.as_ref().unwrap().mode, want(1920, 1080, 144));
    assert!(!out.modes.contains(&want(1920, 1080, 144)));
}

#[test]
fn modes_that_round_to_the_same_hz_are_listed_once_in_head_order() {
    let h = head("DP-1", vec![m(1920, 1080, 59_940, false), m(1280, 720, 60_000, false), m(1920, 1080, 60_000, true)], Some(0));
    assert_eq!(to_output(&h).modes, vec![want(1920, 1080, 60), want(1280, 720, 60)]);
}
