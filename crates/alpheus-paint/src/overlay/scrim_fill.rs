//! `ScrimFill`, what a scrim is painted with.

/// The dim: black at 40 %, premultiplied BGRA (owner's choice, 2026-12-03).
pub const DIM_PIXEL: [u8; 4] = [0, 0, 0, 102];

/// What a scrim is painted with.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScrimFill {
    /// Fully transparent, beside the bar: only catches a click outside the box.
    Clear,
    /// Black at 40 %, over the bar: the prompt that must have the whole screen's attention.
    Dim,
}

/// The scrim's one pixel.
pub fn scrim_pixel(fill: ScrimFill) -> [u8; 4] {
    match fill {
        ScrimFill::Clear => [0; 4],
        ScrimFill::Dim => DIM_PIXEL,
    }
}

/// The scrim's exclusive zone: 0 places a clear one beside the bar, -1 stretches a dim one over it.
pub fn scrim_exclusive_zone(fill: ScrimFill) -> i32 {
    match fill {
        ScrimFill::Clear => 0,
        ScrimFill::Dim => -1,
    }
}
