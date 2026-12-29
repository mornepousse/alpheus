//! `Shape`, the shape part of a style.

/// Where the bar's pixels sit in its surface.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Shape {
    Full,
    Islands,
    Band,
    TwoBands,
    Wings,
    Tab,
    Notch,
}
