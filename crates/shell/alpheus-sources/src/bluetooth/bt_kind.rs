//! `BtKind`, what a device is, from BlueZ's `Icon`.

/// What a device is, from BlueZ's `Icon` (never its address).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BtKind {
    Headset,
    Keyboard,
    Mouse,
    Speaker,
    Phone,
    Other,
}
