//! The buttons of a pointer on the bar or over a popup, the wheel's two directions among them.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Button {
    Left,
    Right,
    Middle,
    WheelUp,
    WheelDown,
}

/// What a pointer does over an open popup, in popup cells (motion, a press, wheel steps, leaving).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PopupPointer {
    Motion,
    Press(Button),
    Scroll(i32),
    Leave,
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
