//! Relative luminance and the contrast ratio.

use crate::theme::contrast::*;
use crate::theme::rgb::Rgb;

fn close(a: f32, b: f32, eps: f32) -> bool {
    (a - b).abs() < eps
}

#[test]
#[expect(clippy::float_cmp, reason = "black's luminance is an exact 0.0")]
fn luminance_of_the_extremes_and_of_each_channel() {
    assert_eq!(luminance(Rgb(0, 0, 0)), 0.0);
    assert!(close(luminance(Rgb(255, 255, 255)), 1.0, 1e-6));
    assert!(close(luminance(Rgb(255, 0, 0)), 0.2126, 1e-6));
    assert!(close(luminance(Rgb(0, 255, 0)), 0.7152, 1e-6));
    assert!(close(luminance(Rgb(0, 0, 255)), 0.0722, 1e-6));
}

#[test]
fn luminance_follows_both_segments_of_the_srgb_curve() {
    // 10/255 = 0.0392 is on the linear segment (c / 12.92); 128/255 on the power one.
    assert!(close(luminance(Rgb(10, 10, 10)), 0.003_035_27, 1e-6));
    assert!(close(luminance(Rgb(128, 128, 128)), 0.215_860_5, 1e-5));
}

#[test]
fn ratio_is_symmetric_and_at_least_one() {
    assert!(close(ratio(Rgb(0, 0, 0), Rgb(255, 255, 255)), 21.0, 1e-4));
    assert!(close(ratio(Rgb(255, 255, 255), Rgb(0, 0, 0)), 21.0, 1e-4));
    assert!(close(ratio(Rgb(30, 30, 46), Rgb(30, 30, 46)), 1.0, 1e-6));
}

#[test]
fn ratio_of_a_known_pair() {
    // Catppuccin Mocha Text on Base, computed with the WCAG formula: 11.3411.
    assert!(close(ratio(Rgb(0xcd, 0xd6, 0xf4), Rgb(0x1e, 0x1e, 0x2e)), 11.3411, 1e-3));
}
