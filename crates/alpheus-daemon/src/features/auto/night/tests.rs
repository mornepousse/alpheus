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
