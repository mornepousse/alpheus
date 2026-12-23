//! `PopupPointer`, what a pointer does over an open popup.

use crate::input::button::Button;

/// What a pointer does over an open popup, in popup cells (motion, a press, wheel steps, leaving).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PopupPointer {
    Motion,
    Press(Button),
    Scroll(i32),
    Leave,
}
