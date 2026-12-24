//! Tests of `Scale`: its labels and its steps.

use crate::displays::scale::Scale;

#[test]
fn scales() {
    assert_eq!(Scale::from_f64(1.0), Some(Scale::ONE));
    assert_eq!(Scale::from_f64(1.333333), Some(Scale(1333)));
    assert_eq!(Scale::from_f64(0.0), None);
    assert_eq!(Scale::from_f64(f64::NAN), None);
    assert_eq!(Scale(1250).label(), "1.25");
    assert_eq!(Scale(1200).label(), "1.2");
    assert_eq!(Scale(1000).label(), "1.0");
    assert_eq!(Scale(1500).label(), "1.5");
}

#[test]
fn scale_steps_clamped_and_snapped_to_the_grid() {
    assert_eq!(Scale(1000).step(1), Scale(1250));
    assert_eq!(Scale(1000).step(-1), Scale(750));
    assert_eq!(Scale(1200).step(1), Scale(1250), "off the grid: to the next notch");
    assert_eq!(Scale(1200).step(-1), Scale(1000), "off the grid: to the previous notch");
    assert_eq!(Scale(500).step(-1), Scale(500), "floor 0.5");
    assert_eq!(Scale(3000).step(1), Scale(3000), "ceiling 3");
}
