use super::*;
use crate::config::BarConfig;
use crate::features::auto::Place;

fn plan() -> NightPlan {
    NightPlan::new(NightLightConfig { place: Place::Hours { from: 1260, to: 420 }, temperature: 4000 })
}

fn lm(minute: u16) -> LocalMinute {
    LocalMinute { date: (2026, 10, 14), minute, offset: 120 }
}

fn minutes(from: Instant, to: Option<Instant>) -> u64 {
    to.expect("a deadline").duration_since(from).as_secs() / 60
}

#[test]
fn a_late_deadline_is_caught_up_by_the_minute_tick() {
    let mut p = plan();
    let t0 = Instant::now();
    // 18:00: the deadline waits for the ramp's first step at 20:31.
    let first = p.check(lm(18 * 60), 0, t0);
    assert_eq!(first.apply, None);
    assert_eq!(minutes(t0, first.deadline), 151);
    // The laptop slept to 22:00: the monotonic deadline has not fired. The clock's tick looks.
    let tick = p.check(lm(22 * 60), 0, t0 + Duration::from_secs(60));
    assert_eq!(tick.apply, Some(4000), "the first look after the sleep puts the night on");
    assert!(tick.deadline.is_some(), "and the deadline follows the new next change");
}

#[test]
fn the_ramp_arms_one_deadline_per_minute_and_none_at_day_rest() {
    let mut p = plan();
    let t0 = Instant::now();
    let noon = p.check(lm(12 * 60), 0, t0);
    assert_eq!(noon.apply, None, "day: nothing to apply");
    assert_eq!(minutes(t0, noon.deadline), 8 * 60 + 31, "day: the one deadline is the ramp's first step");
    let again = p.check(lm(12 * 60 + 1), 0, t0 + Duration::from_secs(60));
    assert_eq!(again, Check::default(), "a tick on the same change touches nothing");
    let ramp = p.check(lm(20 * 60 + 45), 30, t0);
    assert!(ramp.apply.is_some_and(|k| k < DAY_KELVIN));
    assert_eq!(ramp.deadline, Some(t0 + Duration::from_secs(30)), "the ramp: the next minute, 30 s away");
    let next = p.check(lm(20 * 60 + 46), 0, t0 + Duration::from_secs(30));
    assert_eq!(next.deadline, Some(t0 + Duration::from_secs(90)));
}

#[test]
fn a_fired_deadline_arms_again_even_for_the_same_change() {
    let mut p = plan();
    let t0 = Instant::now();
    p.check(lm(12 * 60), 0, t0);
    p.fired();
    assert!(p.check(lm(12 * 60), 0, t0).deadline.is_some(), "an early fire is armed again");
}

#[test]
fn night_light_off_binds_no_gamma_and_arms_no_timer() {
    let auto = AutoApp::new(&BarConfig::default());
    assert!(auto.night.is_none(), "no key: no gamma, no timer");
}

#[test]
fn a_toggle_is_applied_at_once_and_held_until_dawn() {
    let mut p = plan();
    let t0 = Instant::now();
    assert_eq!(p.check(lm(23 * 60), 0, t0).apply, Some(4000), "night");
    p.light.toggle(lm(23 * 60));
    let held = p.check(lm(23 * 60), 0, t0);
    assert_eq!(held.apply, Some(DAY_KELVIN), "the user turned it off: day at once");
    assert_eq!(minutes(t0, held.deadline), 8 * 60 + 30, "the hold ends 30 minutes after dawn, 07:30");
}
