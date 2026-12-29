use super::super::button::*;
use super::super::wheel::Wheel;

#[test]
fn buttons_and_wheel() {
    assert_eq!(button(0x110), Some(Button::Left));
    assert_eq!(button(0x113), None);
    let mut m = Wheel::default();
    // Wheel (recent compositors): value120, discrete at 0, absolute ignored.
    assert_eq!(m.add(15.0, 0, 120), Some(Button::WheelDown));
    assert_eq!(m.add(-15.0, 0, -120), Some(Button::WheelUp));
    assert_eq!(m.add(7.5, 0, 60), None, "fine wheel: half notch");
    assert_eq!(m.add(7.5, 0, 60), Some(Button::WheelDown), "two half-notches = one workspace");
    // Older compositors: discrete alone.
    assert_eq!(m.add(15.0, 1, 0), Some(Button::WheelDown));
    // Touchpad: neither notch nor value120, 30 px accumulated.
    assert_eq!(m.add(12.0, 0, 0), None);
    assert_eq!(m.add(12.0, 0, 0), None);
    assert_eq!(m.add(12.0, 0, 0), Some(Button::WheelDown));
    assert_eq!(m.add(-31.0, 0, 0), Some(Button::WheelUp));
}
