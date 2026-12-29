//! What the night light's tests share.

pub(super) fn near(got: i32, want: i32) {
    assert!((got - want).abs() <= 3, "got {got}, want {want} (+-3)");
}
