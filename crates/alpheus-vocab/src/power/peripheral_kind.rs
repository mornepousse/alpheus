//! `PeripheralKind`, what a device with its own battery is.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PeripheralKind {
    Mouse,
    Keyboard,
    Headset,
    Gamepad,
    Other,
}
