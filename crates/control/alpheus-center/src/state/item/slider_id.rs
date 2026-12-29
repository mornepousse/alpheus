//! `SliderId`, which slider.

/// A slider: the default output's volume, the backlight, or one node of the Sound tab.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SliderId {
    Volume,
    Brightness,
    /// The keyboard backlight, over the LED's own levels.
    Kbd,
    Node(u32),
}
