//! The tests of the mode resolution and of the DisplayLink cap.

use super::support::{dock, m, sixty, step, want};
use crate::model::head::{DISPLAYLINK_MAX_MHZ, to_output};
use crate::model::resolve::{over_cap, resolve_mode};
use crate::model::target::{is_noop, targets};

#[test]
fn sixty_resolves_to_the_current_59_94_without_change() {
    let h = sixty();
    assert_eq!(resolve_mode(&h, want(1920, 1080, 60)), Some(0));
    let t = targets(std::slice::from_ref(&h), &[step("DP-1", want(1920, 1080, 60), 0)]).unwrap();
    assert!(is_noop(&[h], &t));
}

#[test]
fn sixty_prefers_preferred_when_current_differs() {
    let mut h = sixty();
    h.modes.push(m(1920, 1080, 60_010, false));
    h.modes.push(m(1280, 720, 60_000, false));
    h.current = Some(3);
    assert_eq!(resolve_mode(&h, want(1920, 1080, 60)), Some(1));
    // Without a preferred one, the highest wins.
    h.modes[1].preferred = false;
    assert_eq!(resolve_mode(&h, want(1920, 1080, 60)), Some(2));
    assert_eq!(resolve_mode(&h, want(1920, 1080, 75)), None);
}

#[test]
fn displaylink_hides_and_lowers_above_120() {
    let h = dock();
    let out = to_output(&h);
    let hz: Vec<u32> = out.modes.iter().map(|m| m.refresh).collect();
    assert_eq!(hz, vec![120, 60, 100]);
    assert_eq!(resolve_mode(&h, want(1920, 1080, 144)), Some(1));
    assert_eq!(resolve_mode(&h, want(1920, 1080, 120)), Some(1));
    // Nothing of that size at or under the cap: preferred of any size.
    let mut only_fast = dock();
    only_fast.modes.remove(1);
    only_fast.modes.remove(1);
    only_fast.current = Some(0);
    assert_eq!(resolve_mode(&only_fast, want(1920, 1080, 144)), Some(1));
    // A non-DisplayLink head keeps its fast mode.
    let mut plain = dock();
    plain.displaylink = false;
    assert_eq!(resolve_mode(&plain, want(1920, 1080, 144)), Some(0));
    assert_eq!(to_output(&plain).modes.len(), 4);
}

#[test]
fn over_cap_finds_the_highest_mode_at_or_below_120() {
    let mut h = dock();
    assert_eq!(over_cap(&h), None);
    h.current = Some(0);
    assert_eq!(over_cap(&h), Some(1));
    h.modes.insert(1, m(1920, 1080, 119_880, false));
    h.current = Some(0);
    assert_eq!(over_cap(&h), Some(2));
    h.displaylink = false;
    assert_eq!(over_cap(&h), None);
}

#[test]
fn a_current_just_above_the_cap_is_still_lowered() {
    let mut h = dock();
    h.modes.push(m(1920, 1080, 120_400, false));
    h.current = Some(4);
    assert_eq!(over_cap(&h), Some(1));
    // Alone of its size: any size, the preferred first.
    let mut lone = dock();
    lone.modes = vec![m(1920, 1080, 120_400, false), m(1280, 720, 60_000, true), m(1024, 768, 75_000, false)];
    lone.current = Some(0);
    assert_eq!(over_cap(&lone), Some(1));
    // A stale index does not panic.
    lone.current = Some(9);
    assert_eq!(over_cap(&lone), None);
}

#[test]
fn the_cap_is_exactly_120_000_mhz() {
    assert_eq!(DISPLAYLINK_MAX_MHZ, 120_000);
    let mut h = dock();
    h.modes = vec![m(1920, 1080, 120_000, false), m(1920, 1080, 120_001, false)];
    h.current = Some(0);
    let out = to_output(&h);
    assert_eq!(out.modes, vec![want(1920, 1080, 120)]);
    h.current = Some(1);
    assert_eq!(over_cap(&h), Some(0));
    assert_eq!(
        over_cap(&{
            let mut x = h.clone();
            x.current = Some(0);
            x
        }),
        None
    );
}

#[test]
fn the_fallback_prefers_the_preferred_mode_over_the_larger_one() {
    let mut h = dock();
    h.modes = vec![m(3840, 2160, 144_000, false), m(2560, 1440, 60_000, false), m(1280, 720, 60_000, true)];
    h.current = Some(0);
    assert_eq!(resolve_mode(&h, want(3840, 2160, 144)), Some(2));
    h.modes[2].preferred = false;
    assert_eq!(resolve_mode(&h, want(3840, 2160, 144)), Some(1));
}
