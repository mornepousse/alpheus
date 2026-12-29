use super::super::button::Button;
use super::super::wheel::*;
use alpheus_sources::session::tray::gesture::Gesture;
use alpheus_sources::session::tray::orientation::Orientation;

#[test]
fn wheel_scrolls_vertical_and_horizontal() {
    let scroll = |delta, orientation| Gesture::Scroll { delta, orientation };
    assert_eq!(tray_gesture(Button::Left), Gesture::Left);
    assert_eq!(tray_gesture(Button::Right), Gesture::Right);
    assert_eq!(tray_gesture(Button::Middle), Gesture::Middle);
    assert_eq!(tray_gesture(Button::WheelUp), scroll(120, Orientation::Vertical), "wheel up: positive");
    assert_eq!(tray_gesture(Button::WheelDown), scroll(-120, Orientation::Vertical));
    assert_eq!(tray_horizontal(Button::WheelDown), Some(scroll(-120, Orientation::Horizontal)), "right: negative, Plasma's convention");
    assert_eq!(tray_horizontal(Button::WheelUp), Some(scroll(120, Orientation::Horizontal)), "left: positive");
    assert_eq!(tray_horizontal(Button::Left), None);
    // Through the wheel accumulator, as wayland/app/mod.rs feeds it: Wayland's
    // positive value120 is down (vertical) or right (horizontal).
    let mut w = Wheel::default();
    assert_eq!(w.add(15.0, 0, 120).map(tray_gesture), Some(scroll(-120, Orientation::Vertical)));
    assert_eq!(w.add(-15.0, 0, -120).and_then(tray_horizontal), Some(scroll(120, Orientation::Horizontal)));
}

#[test]
fn stop_resets_the_continuous_remainder_and_the_notch_accumulator() {
    let mut m = Wheel::default();
    assert_eq!(m.add(25.0, 0, 0), None, "stays under the 30 px threshold");
    m.stop();
    assert_eq!(m.add(5.0, 0, 0), None, "reset: 25 + 5 would have triggered it without the stop");
    // Same for the value120 accumulator (fine notch, two half-notches).
    assert_eq!(m.add(0.0, 0, 60), None, "half-notch");
    m.stop();
    assert_eq!(m.add(0.0, 0, 60), None, "reset: 60 + 60 would have triggered it without the stop");
}
