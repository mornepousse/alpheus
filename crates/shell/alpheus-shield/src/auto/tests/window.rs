//! Tests of the night's window and the temperature at a minute.

use super::support::near;
use crate::auto::night::window::Window;
use crate::auto::night::window::kelvin_at;
use crate::auto::night::window::window;
use alpheus_config::commands::place::Place;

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
fn a_dst_day_uses_that_days_offset() {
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
