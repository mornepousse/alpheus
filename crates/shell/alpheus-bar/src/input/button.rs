//! `Button`, a pointer's button on the bar or over a popup, wheel directions included.
//!
//! The wheel's two directions are buttons here.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Button {
    Left,
    Right,
    Middle,
    WheelUp,
    WheelDown,
}

/// Wayland button (evdev BTN_* codes) → bar button.
pub fn button(code: u32) -> Option<Button> {
    match code {
        0x110 => Some(Button::Left),
        0x111 => Some(Button::Right),
        0x112 => Some(Button::Middle),
        _ => None,
    }
}
