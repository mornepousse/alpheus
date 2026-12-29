//! `Wheel`, scroll events added up into notches, and a notch as a tray item's gesture.

use crate::input::button::Button;
use alpheus_sources::session::tray::gesture::Gesture;
use alpheus_sources::session::tray::orientation::Orientation;

/// Notch size of `Gesture::Scroll` (Qt's angle delta,
/// what Plasma sends).
pub const SCROLL_NOTCH: i32 = 120;

/// Continuous scroll (touchpad) that counts as one wheel notch.
pub const CONTINUOUS_STEP: f64 = 30.0;

/// One wheel notch in `value120` (wl_pointer v8+, sent by Hyprland and niri;
/// `discrete` is no longer sent by recent compositors).
const NOTCH_120: i32 = 120;

#[derive(Debug, Default)]
pub struct Wheel {
    accumulated: f64,
    accumulated120: i32,
}

impl Wheel {
    /// One wheel notch (value120 accumulated to ±120, or discrete from
    /// older compositors), or 30 px of continuous scroll, = one workspace.
    /// Wayland: positive = downward.
    pub fn add(&mut self, absolute: f64, discrete: i32, value120: i32) -> Option<Button> {
        if value120 != 0 {
            self.accumulated = 0.0;
            self.accumulated120 += value120;
            if self.accumulated120.abs() >= NOTCH_120 {
                let b = direction(self.accumulated120 > 0);
                self.accumulated120 = 0;
                return Some(b);
            }
            return None;
        }
        if discrete != 0 {
            self.accumulated = 0.0;
            return Some(direction(discrete > 0));
        }
        self.accumulated += absolute;
        if self.accumulated >= CONTINUOUS_STEP {
            self.accumulated = 0.0;
            Some(Button::WheelDown)
        } else if self.accumulated <= -CONTINUOUS_STEP {
            self.accumulated = 0.0;
            Some(Button::WheelUp)
        } else {
            None
        }
    }

    /// Clears the continuous remainder and the notch accumulator: nothing
    /// carries over to the next gesture. Called from wayland/app/mod.rs when
    /// Wayland says THIS wheel gesture is over — `wl_pointer::axis_source`
    /// at `AxisScroll::stop` (`axis_stop`, a touchpad lifted) and
    /// `wl_pointer::leave` (pointer left the surface) — otherwise a
    /// remainder close to the threshold would wrongly combine with the next
    /// gesture.
    pub fn stop(&mut self) {
        self.accumulated = 0.0;
        self.accumulated120 = 0;
    }
}

fn direction(positive: bool) -> Button {
    if positive { Button::WheelDown } else { Button::WheelUp }
}

/// A bar button on a tray icon → its gesture: Left/Right/Middle; WheelUp →
/// Scroll(+120, Vertical), WheelDown → Scroll(-120, Vertical) (positive for
/// wheel up).
pub fn tray_gesture(b: Button) -> Gesture {
    let vertical = |delta| Gesture::Scroll { delta, orientation: Orientation::Vertical };
    match b {
        Button::Left => Gesture::Left,
        Button::Right => Gesture::Right,
        Button::Middle => Gesture::Middle,
        Button::WheelUp => vertical(SCROLL_NOTCH),
        Button::WheelDown => vertical(-SCROLL_NOTCH),
    }
}

/// The horizontal wheel (a second `Wheel` fed with the horizontal axis, where
/// "down" is right): WheelDown (right) → -120, WheelUp (left) → +120,
/// Horizontal; a click is not a horizontal gesture.
///
/// Flipped from the naive mapping (right = positive) to match what Plasma
/// actually sends: qtbase negates Wayland's `value120` on both axes
/// (`qwaylandinputdevice.cpp`, `FrameData::angleDelta()` returns
/// `-delta120`), and Plasma passes `wheel.angleDelta.x` through unchanged for
/// its "horizontal" signal — so under Plasma, right is -120 and left is
/// +120. Vertical is unaffected (up stays +120, matching Qt's own vertical
/// convention). A libayatana-based tray item that assumes "right = positive"
/// will read our horizontal scrolls backwards under Plasma too — expected,
/// not a bug we can fix on our side.
pub fn tray_horizontal(b: Button) -> Option<Gesture> {
    let horizontal = |delta| Some(Gesture::Scroll { delta, orientation: Orientation::Horizontal });
    match b {
        Button::WheelDown => horizontal(-SCROLL_NOTCH),
        Button::WheelUp => horizontal(SCROLL_NOTCH),
        Button::Left | Button::Right | Button::Middle => None,
    }
}
