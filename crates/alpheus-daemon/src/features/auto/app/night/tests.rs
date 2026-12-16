use super::*;
use crate::features::auto::Place;

fn plan() -> NightPlan {
    NightPlan::new(NightLightConfig { place: Place::Hours { from: 1260, to: 420 }, temperature: 4000 })
}

fn lm(minute: u16) -> LocalMinute {
    LocalMinute { date: (2026, 10, 14), minute, offset: 120 }
}

#[test]
fn a_late_tick_is_caught_up_by_the_next_one() {
    let mut p = plan();
    assert_eq!(p.check(lm(18 * 60)), None, "18:00: day, nothing to apply");
    // The laptop slept to 22:00: the first tick after it looks at the clock, not at what was due.
    assert_eq!(p.check(lm(22 * 60)), Some(4000), "the first look after the sleep puts the night on");
}

#[test]
fn the_ramp_applies_one_step_per_minute_and_nothing_at_day_rest() {
    let mut p = plan();
    assert_eq!(p.check(lm(12 * 60)), None, "day: nothing to apply");
    assert_eq!(p.check(lm(12 * 60 + 1)), None, "day rest: still nothing");
    let step = p.check(lm(20 * 60 + 45)).expect("a ramp step");
    assert!(step < DAY_KELVIN);
    let next = p.check(lm(20 * 60 + 46)).expect("the next minute, the next step");
    assert!(next < step, "warmer");
}

#[test]
fn a_second_tick_in_the_same_minute_does_not_look_again() {
    let mut p = plan();
    assert_eq!(p.check(lm(23 * 60)), Some(4000));
    // Not through `toggle`: the schedule changes under the plan, and the same minute is not read again.
    p.light.toggle(lm(23 * 60));
    assert_eq!(p.check(lm(23 * 60)), None, "a clock showing seconds ticks every second: the minute is checked once");
    assert_eq!(p.check(lm(23 * 60 + 1)), Some(DAY_KELVIN), "the next minute reads the schedule");
}

#[test]
fn a_toggle_is_applied_at_once_and_held_until_dawn() {
    let mut p = plan();
    assert_eq!(p.check(lm(23 * 60)), Some(4000), "night");
    p.toggle(lm(23 * 60));
    assert_eq!(p.check(lm(23 * 60)), Some(DAY_KELVIN), "the user turned it off: day at once, in the same minute");
    assert_eq!(p.check(lm(5 * 60)), None, "held to the dawn");
}

#[test]
fn a_second_tick_in_the_same_minute_is_not_looked_at_at_all() {
    let mut p = plan();
    let epoch = 1_800_000_000; // a whole minute
    assert!(p.check_at(epoch).is_some(), "the first tick of a minute is looked at");
    assert_eq!(p.check_at(epoch + 1), None, "a seconds clock: the same minute is not looked at again");
    assert_eq!(p.check_at(epoch + 59), None);
    assert!(p.check_at(epoch + 60).is_some(), "the next minute is");
    assert_eq!(p.check_at(epoch + 61), None);
    p.toggle(local_minute(epoch + 61));
    assert!(p.check_at(epoch + 62).is_some(), "a toggle forgets the minute");
}

#[test]
fn night_body_is_off_without_the_table() {
    let auto = AutoApp::new(&BarConfig::default());
    assert_eq!(night_body(&auto, 1_800_000_000), NightBody::Off);
}

#[test]
fn the_body_says_the_row() {
    use alpheus_common::wire::night::NightState;
    assert_eq!(body_of(NightRow::Auto), NightBody::On { state: NightState::Auto, in_use: false });
    assert_eq!(body_of(NightRow::OnUntil(432)), NightBody::On { state: NightState::OnUntil(432), in_use: false });
    assert_eq!(body_of(NightRow::OffUntil(450)), NightBody::On { state: NightState::OffUntil(450), in_use: false });
    assert_eq!(body_of(NightRow::InUse), NightBody::On { state: NightState::Auto, in_use: true });
}

#[test]
fn a_set_is_applied_at_once_by_the_plan() {
    let mut p = plan();
    assert_eq!(p.check(lm(23 * 60)), Some(4000), "night");
    p.set(lm(23 * 60), NightSet::Off);
    assert_eq!(p.check(lm(23 * 60)), Some(DAY_KELVIN), "off at once, in the same minute");
    p.set(lm(23 * 60), NightSet::Auto);
    assert_eq!(p.check(lm(23 * 60)), Some(4000), "auto at once too");
}
