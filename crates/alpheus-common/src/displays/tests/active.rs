//! Tests of a rotation's label.

use crate::displays::active::rotation_label;

#[test]
fn rotations() {
    assert_eq!(rotation_label(0), "0°");
    assert_eq!(rotation_label(3), "270°");
    assert_eq!(rotation_label(5), "flipped 90°");
}
