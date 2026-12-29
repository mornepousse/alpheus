//! `Gesture`, what the pointer did on a tray icon.

use crate::session::tray::orientation::Orientation;

/// What the pointer did on a tray icon.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Gesture {
    Left,
    Right,
    Middle,
    Scroll { delta: i32, orientation: Orientation },
}
