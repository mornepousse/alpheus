//! Tests of a colour temperature's white point.

use crate::auto::night::ramp::whitepoint;

#[test]
#[expect(clippy::float_cmp, reason = "6500 K is white and 1000 K's blue is clamped to 0.0: both set exactly")]
fn whitepoint_of_day_is_white_and_of_candle_has_no_blue() {
    assert_eq!(whitepoint(6500), [1.0, 1.0, 1.0]);
    let w = whitepoint(4000);
    for (got, want) in w.iter().zip([1.0, 0.81, 0.66]) {
        assert!((got - want).abs() <= 0.01, "{w:?}");
    }
    assert_eq!(whitepoint(1000)[2], 0.0);
}
