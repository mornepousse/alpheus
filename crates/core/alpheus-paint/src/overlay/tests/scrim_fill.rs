use crate::overlay::scrim_fill::{DIM_PIXEL, ScrimFill, scrim_exclusive_zone, scrim_pixel};

#[test]
fn dim_is_black_at_forty_percent() {
    assert_eq!(DIM_PIXEL, [0, 0, 0, 102], "40 % of 255, premultiplied: black stays 0");
    assert_eq!(scrim_pixel(ScrimFill::Dim), DIM_PIXEL);
}

#[test]
fn clear_stays_transparent() {
    assert_eq!(scrim_pixel(ScrimFill::Clear), [0; 4]);
}

#[test]
fn dim_covers_the_bar_clear_does_not() {
    assert_eq!(scrim_exclusive_zone(ScrimFill::Clear), 0, "beside the bar");
    assert_eq!(scrim_exclusive_zone(ScrimFill::Dim), -1, "over the bar");
}
