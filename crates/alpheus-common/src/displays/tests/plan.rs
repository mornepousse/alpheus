//! Tests of `Plan`: the steps between two states.

use crate::displays::active::Active;
use crate::displays::plan::Plan;
use crate::displays::step::Step;
use crate::displays::testing::*;

#[test]
fn plan_between_two_states_activations_first() {
    let cur = machine();
    let moved = Active { x: 0, ..cur[1].active.clone().unwrap() };
    let target = vec![
        ("eDP-1".to_string(), None),
        ("DVI-I-1".to_string(), Some(moved.clone())),
        ("HDMI-A-1".to_string(), cur[2].active.clone()), // unchanged: absent from the plan
        ("DP-9".to_string(), None),                      // unknown: ignored
    ];
    let p = Plan::between(&cur, &target);
    assert_eq!(p.steps, vec![Step { output: "DVI-I-1".into(), active: Some(moved) }, Step { output: "eDP-1".into(), active: None },]);
    assert!(p.touches("eDP-1") && !p.touches("HDMI-A-1"));
}
