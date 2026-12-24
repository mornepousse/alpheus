//! Tests of the sunrise and the sunset.

use super::support::near;
use crate::auto::night::sun::Sun;
use crate::auto::night::sun::sun_times;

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
