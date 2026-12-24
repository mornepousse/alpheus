//! `Active`, the setting of an enabled output, and its rotation's label.

use super::mode::Mode;
use super::scale::Scale;

/// Setting of an enabled output (logical coordinates, as the compositor reports them).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Active {
    pub mode: Mode,
    pub x: i32,
    pub y: i32,
    pub scale: Scale,
    pub transform: u8,
}

/// Output rotation (0-7, `wl_output_transform`): "0°", "90°"…; 4 to 7 are
/// the flipped variants.
pub fn rotation_label(t: u8) -> String {
    let deg = u32::from(t % 4) * 90;
    if t >= 4 { format!("flipped {deg}°") } else { format!("{deg}°") }
}
