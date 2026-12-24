use super::request::{body_of, night_body};
use super::*;
use alpheus_common::wire::night::NightBody;
use alpheus_config::commands::place::Place;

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
    use alpheus_common::wire::night::state::NightState;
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

fn hours(from: u16, to: u16) -> NightLightConfig {
    NightLightConfig { place: Place::Hours { from, to }, temperature: 4000 }
}

#[test]
fn night_light_set_creates_the_machine_and_unset_drops_it_and_the_gamma_objects() {
    let (a, b) = (hours(1260, 420), hours(1380, 360));
    assert_eq!(night_move(None, None), NightMove::Keep);
    assert_eq!(night_move(None, Some(&a)), NightMove::Bind, "set: the manager is bound, the machine made");
    assert_eq!(night_move(Some(&a), Some(&a)), NightMove::Keep, "the same value is not a change");
    assert_eq!(night_move(Some(&a), Some(&b)), NightMove::Replace, "a new schedule keeps the manager");
    assert_eq!(night_move(Some(&a), None), NightMove::Drop, "unset: the controls and the manager go with the machine");
}

#[test]
fn a_ramp_in_progress_restarts_from_the_current_temperature() {
    let mut p = plan();
    let mid = p.check(lm(20 * 60 + 45)).expect("a ramp step of 21:00 to 07:00");
    assert!(mid < DAY_KELVIN && mid > 4000);
    // A warmer night, the same minute: the plan goes on from the temperature on the screen (one
    // step towards the new night), not from day.
    p.replace(NightLightConfig { place: Place::Hours { from: 1260, to: 420 }, temperature: 3000 });
    assert_eq!(p.applied, mid, "what is on the screen is kept as the starting point");
    let next = p.check(lm(20 * 60 + 45)).expect("the same minute is looked at again");
    assert!(next < mid && next > 3000, "a step down from the current temperature, mid-ramp");
    // A schedule that gives the same temperature now writes nothing.
    let mut q = plan();
    q.check(lm(23 * 60));
    q.replace(hours(1200, 480));
    assert_eq!(q.check(lm(23 * 60)), None, "4000 K is in force and stays");
    // The user's hold belonged to the old schedule.
    let mut h = plan();
    h.check(lm(23 * 60));
    h.toggle(lm(23 * 60));
    assert_eq!(h.check(lm(23 * 60)), Some(DAY_KELVIN), "held off");
    h.replace(hours(1260, 420));
    assert_eq!(h.check(lm(23 * 60)), Some(4000), "the new schedule starts with no hold");
}
