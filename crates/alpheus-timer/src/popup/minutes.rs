//! The Timer row's length in minutes, and its steps.

/// The longest countdown the popup's Timer row can be set to, in minutes (the shortest is 1).
pub(super) const MINUTES_MAX: u32 = 180;

/// The countdown row's length, in minutes, moved by `delta` steps (negative goes down). A step is
/// one minute below 10 and five minutes from 10 up, within 1 to 180. From 12, up goes to 15 and
/// down goes to 10: above 10 the steps land on multiples of five.
pub fn step_minutes(m: u32, delta: i32) -> u32 {
    let mut m = m.clamp(1, MINUTES_MAX);
    for _ in 0..delta.unsigned_abs() {
        let stepped = if delta > 0 { step_up(m) } else { step_down(m) };
        m = stepped.clamp(1, MINUTES_MAX);
    }
    m
}

/// One step up: +1 below 10, else the next multiple of five.
fn step_up(m: u32) -> u32 {
    if m < 10 { m + 1 } else { (m / 5 + 1) * 5 }
}

/// One step down: -1 up to 10, else the multiple of five below.
fn step_down(m: u32) -> u32 {
    if m <= 10 { m - 1 } else { (m - 1) / 5 * 5 }
}
