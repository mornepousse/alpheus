//! Tests of the Timer row's length (`minutes.rs`): its steps.

use crate::popup::minutes::step_minutes;

#[test]
fn step_minutes_steps_one_then_five() {
    for (from, delta, to) in
        [(1, -1, 1), (9, 1, 10), (10, 1, 15), (10, -1, 9), (15, -1, 10), (12, -1, 10), (12, 1, 15), (180, 1, 180), (9, 3, 20)]
    {
        assert_eq!(step_minutes(from, delta), to, "{from} {delta:+}");
    }
}
