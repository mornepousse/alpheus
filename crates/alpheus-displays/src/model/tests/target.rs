//! The tests of the targets and of the no-op diff.

use super::support::{head, m, sixty, step, want};
use crate::model::head::to_output;
use crate::model::head_mode::hz;
use crate::model::target::{KEEP, Target, is_noop, targets};
use alpheus_common::displays::step::Step;

#[test]
fn targets_keep_unmentioned_heads() {
    let mut a = sixty();
    a.x = 1920;
    a.scale = 1.5;
    a.transform = 1;
    let b = head("DP-2", vec![m(2560, 1440, 144_000, true)], Some(0));
    let off = head("DP-3", vec![m(1280, 1024, 60_000, true)], None);
    let t = targets(&[a, b, off], &[step("DP-2", want(2560, 1440, 144), 5)]).unwrap();
    assert_eq!(t.len(), 3);
    assert_eq!(t[0].state, Some((0, 1920, 0, 1.5, 1)));
    assert_eq!(t[1].state, Some((0, 5, 0, 1.0, 0)));
    assert_eq!(t[2].state, None);
}

#[test]
fn targets_refuse_all_off() {
    let h = sixty();
    let off = Step { output: "DP-1".into(), active: None };
    assert_eq!(targets(std::slice::from_ref(&h), &[off]).unwrap_err(), "refused: no screen would stay on");
    let bad = step("DP-1", want(800, 600, 60), 0);
    assert_eq!(targets(&[h], &[bad]).unwrap_err(), "DP-1: no such mode");
}

#[test]
fn noop_tolerates_scale_rounding() {
    let mut h = sixty();
    h.scale = 1.333_333;
    let same = |scale: f64, x: i32, state: bool| {
        let t = vec![Target { name: "DP-1".into(), state: state.then_some((0, x, 0, scale, 0)) }];
        is_noop(std::slice::from_ref(&h), &t)
    };
    assert!(same(1.333, 0, true));
    assert!(!same(1.4, 0, true));
    assert!(!same(1.333, 7, true));
    assert!(!same(1.333, 0, false));
}

#[test]
fn an_enabled_head_with_an_unknown_mode_stays_enabled() {
    let mut a = sixty();
    a.current = None;
    a.x = 40;
    let b = head("DP-2", vec![m(2560, 1440, 144_000, true)], Some(0));
    let t = targets(&[a.clone(), b.clone()], &[]).unwrap();
    assert_eq!(t[0].state, Some((KEEP, 40, 0, 1.0, 0)));
    assert!(is_noop(&[a.clone(), b], &t));
    // Not "all off" when the only enabled head has no known mode.
    assert!(targets(std::slice::from_ref(&a), &[]).is_ok());
    // A stale index is the same as an unknown mode.
    a.current = Some(99);
    assert_eq!(targets(std::slice::from_ref(&a), &[]).unwrap()[0].state.unwrap().0, KEEP);
}

#[test]
fn noop_fails_on_every_field() {
    let mut h = sixty();
    h.modes.push(m(1280, 720, 60_000, false));
    h.x = 10;
    h.y = 20;
    h.transform = 1;
    let base = (0, 10, 20, 1.0, 1);
    let check = |state: Option<(usize, i32, i32, f64, u8)>| is_noop(std::slice::from_ref(&h), &[Target { name: "DP-1".into(), state }]);
    assert!(check(Some(base)));
    assert!(!check(Some((2, 10, 20, 1.0, 1))));
    assert!(!check(Some((0, 10, 21, 1.0, 1))));
    assert!(!check(Some((0, 10, 20, 1.0, 2))));
    assert!(!check(None));
    assert!(check(Some((0, 10, 20, 1.004, 1))));
    assert!(!check(Some((0, 10, 20, 1.006, 1))));
    let mut off = h.clone();
    off.enabled = false;
    off.current = None;
    assert!(!is_noop(&[off.clone()], &[Target { name: "DP-1".into(), state: Some(base) }]));
    assert!(is_noop(&[off], &[Target { name: "DP-1".into(), state: None }]));
}

#[test]
fn odd_values_are_sanitised() {
    assert_eq!(hz(i32::MAX), 2_147_484);
    assert_eq!(hz(-5), 0);
    assert_eq!((hz(59_499), hz(59_500), hz(59_940)), (59, 60, 60));
    let mut h = sixty();
    h.scale = f64::NAN;
    h.transform = 9;
    assert_eq!(targets(std::slice::from_ref(&h), &[]).unwrap()[0].state, Some((0, 0, 0, 1.0, 0)));
    let mut bad = sixty();
    bad.modes.push(m(-1920, 1080, 60_000, false));
    assert_eq!(to_output(&bad).modes, vec![want(1920, 1080, 60)]);
}
