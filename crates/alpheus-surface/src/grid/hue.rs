//! `Hue`, one of the theme's seven hues.

/// The seven named hues of a theme (`Roles::hues`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Hue {
    Red,
    Orange,
    Yellow,
    Green,
    Cyan,
    Blue,
    Purple,
}
