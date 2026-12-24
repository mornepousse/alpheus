//! The samples of a decoded pixel.

/// The samples of a decoded pixel, 8 bits each, interleaved.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Format {
    Gray,
    GrayAlpha,
    Rgb,
    Rgba,
    /// Plain ink, 0 = no ink, 255 = full (jpeg-decoder undoes Adobe's inversion itself).
    Cmyk,
}

impl Format {
    pub(super) fn channels(self) -> usize {
        match self {
            Format::Gray => 1,
            Format::GrayAlpha => 2,
            Format::Rgb => 3,
            Format::Rgba | Format::Cmyk => 4,
        }
    }
}
