use super::ramp::{fill_ramp, whitepoint};
use super::sun::{Sun, sun_times};
use super::*;
use crate::features::auto::Place;

fn near(got: i32, want: i32) {
    assert!((got - want).abs() <= 3, "got {got}, want {want} (+-3)");
}

fn times(lat: f64, lon: f64, y: i32, m: u8, d: u8) -> (i32, i32) {
    match sun_times(lat, lon, y, m, d) {
        Sun::Times { rise, set } => (rise, set),
        other => panic!("{other:?}"),
    }
}

#[test]
fn sun_times_match_the_reference_values() {
    let (r, s) = times(48.85, 2.35, 2026, 6, 21);
    near(r, 226);
    near(s, 1197);
    let (r, s) = times(48.85, 2.35, 2026, 12, 21);
    near(r, 461);
    near(s, 956);
    let (r, s) = times(48.85, 2.35, 2026, 3, 20);
    near(r, 356);
    near(s, 1082);
    // Sydney's sunrise is the evening before in UTC: 18:41, the day before.
    let (r, s) = times(-33.87, 151.21, 2026, 12, 21);
    near(r, -319);
    near(s, 545);
    let (r, s) = times(-0.18, -78.47, 2026, 9, 23);
    near(r, 663);
    near(s, 1390);
}

#[test]
fn the_poles_have_no_sunset_or_no_sunrise() {
    assert_eq!(sun_times(69.65, 18.96, 2026, 6, 21), Sun::MidnightSun);
    assert_eq!(sun_times(69.65, 18.96, 2026, 12, 21), Sun::PolarNight);
}

#[test]
fn whitepoint_of_day_is_white_and_of_candle_has_no_blue() {
    assert_eq!(whitepoint(6500), [1.0, 1.0, 1.0]);
    let w = whitepoint(4000);
    for (got, want) in w.iter().zip([1.0, 0.81, 0.66]) {
        assert!((got - want).abs() <= 0.01, "{w:?}");
    }
    assert_eq!(whitepoint(1000)[2], 0.0);
}

#[test]
fn the_day_ramp_is_the_identity() {
    let r = fill_ramp(256, 6500);
    assert_eq!(r.len(), 768);
    for t in 0..3 {
        assert_eq!(r[t * 256], 0);
        assert_eq!(r[t * 256 + 255], 65535);
        assert_eq!(r[t * 256 + 128], (128.0_f64 / 255.0 * 65535.0).round() as u16);
    }
    let warm = fill_ramp(256, 4000);
    assert_eq!(warm[255], 65535, "red is untouched");
    assert!(warm[512 + 255] < 50_000, "blue is cut");
}

fn w() -> Window {
    Window { dusk: Some(1260), dawn: Some(420) }
}

#[test]
fn kelvin_follows_the_ramp_in_whole_minutes() {
    let k = |m| kelvin_at(m, &w(), 4000);
    assert_eq!((k(1229), k(1230)), (6500, 6500));
    assert!(k(1231) < 6500);
    assert!((i32::from(k(1245)) - 5250).abs() <= 50);
    assert_eq!((k(1260), k(0), k(420)), (4000, 4000, 4000));
    assert!((i32::from(k(435)) - 5250).abs() <= 50);
    assert_eq!((k(450), k(600)), (6500, 6500));
    assert_eq!(kelvin_at(100, &Window::night(), 4000), 4000);
    assert_eq!(kelvin_at(700, &Window::day(), 4000), 6500);
}

#[test]
fn the_next_change_is_the_next_step_or_the_next_ramp() {
    assert_eq!(next_change(600, &w()), Some(1231));
    assert_eq!(next_change(1240, &w()), Some(1241));
    assert_eq!(next_change(1261, &w()), Some(421));
    assert_eq!(next_change(451, &w()), Some(1231));
    assert_eq!(next_change(10, &Window::night()), None);
    assert_eq!(next_change(10, &Window::day()), None);
}

#[test]
fn next_change_on_a_dst_day_uses_that_days_offset() {
    // Paris, the day the clocks go forward: sunset 18:16 UTC is 20:16 on the +120 clock.
    let place = Place::Sun { latitude: 48.85, longitude: 2.35 };
    let w = window(&place, (2026, 3, 29), 120);
    let dusk = i32::from(w.dusk.unwrap());
    near(dusk, 20 * 60 + 16);
    let wrong = window(&place, (2026, 3, 29), 60);
    assert!((i32::from(wrong.dusk.unwrap()) - dusk).abs() == 60, "one hour apart, never a day");
}

#[test]
fn fixed_hours_are_the_window() {
    let place = Place::Hours { from: 1260, to: 420 };
    for date in [(2026, 1, 1), (2026, 7, 14)] {
        assert_eq!(window(&place, date, 120), Window { dusk: Some(1260), dawn: Some(420) });
    }
}

#[test]
fn a_polar_place_is_a_constant_window() {
    let place = Place::Sun { latitude: 69.65, longitude: 18.96 };
    assert_eq!(window(&place, (2026, 6, 21), 120), Window::day());
    assert_eq!(window(&place, (2026, 12, 21), 60), Window::night());
}

fn light() -> NightLight {
    NightLight::new(NightLightConfig { place: Place::Hours { from: 1260, to: 420 }, temperature: 4000 })
}

fn lm(day: u8, minute: u16) -> LocalMinute {
    LocalMinute { date: (2026, 10, day), minute, offset: 120 }
}

#[test]
fn toggle_at_night_holds_off_until_dawn() {
    let mut n = light();
    assert_eq!(n.at(lm(4, 1380)), 4000);
    n.toggle(lm(4, 1380));
    assert_eq!(n.at(lm(4, 1381)), 6500);
    assert_eq!(n.row(lm(4, 1381), false), NightRow::OffUntil(450));
    assert_eq!(n.at(lm(5, 100)), 6500, "held through the night");
    assert_eq!(n.at(lm(5, 449)), 6500);
    assert_eq!(n.at(lm(5, 450)), 6500);
    assert_eq!(n.row(lm(5, 450), false), NightRow::Auto, "back to the schedule at the end of the dawn");
    assert_eq!(n.at(lm(5, 1245)), 5250, "the evening ramp is the schedule's again");
}

#[test]
fn toggle_by_day_holds_on_until_dusk() {
    let mut n = light();
    assert_eq!(n.at(lm(4, 720)), 6500);
    n.toggle(lm(4, 720));
    assert_eq!(n.at(lm(4, 721)), 4000);
    assert_eq!(n.row(lm(4, 721), false), NightRow::OnUntil(1260));
    assert_eq!(n.at(lm(4, 1259)), 4000, "not the ramp the schedule would give");
    assert_eq!(n.at(lm(4, 1260)), 4000);
    assert_eq!(n.row(lm(4, 1260), false), NightRow::Auto);
    assert_eq!(n.at(lm(5, 430)), 4833, "the morning ramp runs: the override is gone");
}

#[test]
fn toggle_during_a_ramp_stops_it_at_the_chosen_end() {
    let mut n = light();
    assert!(n.at(lm(4, 1245)) < 6500);
    n.toggle(lm(4, 1245));
    assert_eq!(n.at(lm(4, 1246)), 6500);
    assert_eq!(n.at(lm(4, 1300)), 6500, "the night stays off");
    assert_eq!(n.row(lm(4, 1300), false), NightRow::OffUntil(450));
    // The morning ramp, on the other side: a toggle holds the day at once.
    let mut m = light();
    assert!(m.at(lm(5, 435)) < 6500);
    m.toggle(lm(5, 435));
    assert_eq!(m.at(lm(5, 436)), 6500);
    assert_eq!(m.row(lm(5, 436), false), NightRow::OffUntil(450));
    assert_eq!(m.at(lm(5, 450)), 6500);
}

#[test]
fn toggle_twice_is_auto() {
    for (day, minute) in [(4, 720), (4, 1380), (4, 1245)] {
        let mut n = light();
        let before = n.at(lm(day, minute));
        n.toggle(lm(day, minute));
        n.toggle(lm(day, minute));
        assert_eq!(n.row(lm(day, minute), false), NightRow::Auto, "{minute}");
        assert_eq!(n.at(lm(day, minute)), before, "{minute}");
    }
}

#[test]
fn row_text() {
    assert_eq!(NightRow::Auto.to_string(), "auto");
    assert_eq!(NightRow::OnUntil(21 * 60 + 4).to_string(), "on until 21:04");
    assert_eq!(NightRow::OffUntil(7 * 60 + 12).to_string(), "off until 07:12");
    assert_eq!(NightRow::InUse.to_string(), "in use");
    assert_eq!(light().row(lm(4, 720), true), NightRow::InUse, "another gamma client wins the row");
}

#[test]
fn the_next_change_is_the_override_s_end_while_one_holds() {
    let mut n = light();
    assert_eq!(n.next_change(lm(4, 720)), Some(lm(4, 1231)));
    n.toggle(lm(4, 720));
    assert_eq!(n.next_change(lm(4, 721)), Some(lm(4, 1260)));
    // From the end of the night's last step, tomorrow's first one.
    assert_eq!(light().next_change(lm(4, 1261)), Some(lm(5, 421)));
}

#[test]
fn a_constant_window_changes_at_the_next_midnight_at_most() {
    let dec = |day: u8, minute: u16| LocalMinute { date: (2026, 12, day), minute, offset: 60 };
    let mut n = NightLight::new(NightLightConfig { place: Place::Sun { latitude: 69.65, longitude: 18.96 }, temperature: 4000 });
    assert_eq!(n.at(dec(21, 600)), 4000, "the polar night");
    assert_eq!(n.next_change(dec(21, 600)), Some(dec(22, 0)), "a constant day is looked at again at the midnight");
    n.toggle(dec(21, 600));
    assert_eq!(n.at(dec(21, 601)), 6500);
    assert_eq!(n.next_change(dec(21, 601)), Some(dec(22, 0)), "no dawn to wait for: held to the midnight");
}

#[test]
fn a_hold_across_the_clocks_changing_is_judged_in_utc() {
    // Paris, 2026-03-28 23:00 at +60: forced off until the dawn's end, over the night the clocks go
    // forward. The end is kept as an instant, so it is read on the new clock: one hour off at most.
    let mut n = light();
    let before = LocalMinute { date: (2026, 3, 28), minute: 1380, offset: 60 };
    n.toggle(before);
    let after = |minute| LocalMinute { date: (2026, 3, 29), minute, offset: 120 };
    assert_eq!(n.row(after(300), false), NightRow::OffUntil(510), "07:30 on the old clock is 08:30 on the new");
    assert_eq!(n.next_change(after(300)), Some(after(510)));
    assert_eq!(n.row(after(480), false), NightRow::OffUntil(510), "08:00: the wall clock alone would say it ended");
    assert_eq!(n.at(after(500)), 6500, "still held at 08:20");
    assert_eq!(n.row(after(511), false), NightRow::Auto, "gone one minute past it");
}

#[test]
fn the_evening_before_the_polar_night_looks_again_at_the_midnight() {
    // Tromso: the last evening with a sunset. Tomorrow is night all day, as the end of today is.
    let place = Place::Sun { latitude: 69.65, longitude: 18.96 };
    let first = (11..=12u8)
        .flat_map(|m| (1..=30u8).map(move |d| (2026, m, d)))
        .find(|&(y, m, d)| sun_times(69.65, 18.96, y, m, d) == Sun::PolarNight)
        .expect("the polar night starts in autumn");
    let eve = LocalMinute { date: (first.0, first.1, first.2 - 1), minute: 1400, offset: 60 };
    let n = NightLight::new(NightLightConfig { place, temperature: 4000 });
    assert_eq!(n.next_change(eve), Some(LocalMinute { date: first, minute: 0, offset: 60 }));
}

#[test]
fn the_steps_follow_the_configured_temperature() {
    // A night of 6499 K moves by one kelvin in 30 minutes: only the steps that change count.
    let mut n = NightLight::new(NightLightConfig { place: Place::Hours { from: 1260, to: 420 }, temperature: 6499 });
    assert_eq!(n.at(lm(4, 1235)), 6500, "rounded: the ramp has not moved yet");
    assert_eq!(n.next_change(lm(4, 1235)), Some(lm(4, 1246)), "the step that finally moves");
}
