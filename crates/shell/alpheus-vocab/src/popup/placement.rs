//! The parameters of the popup's `xdg_positioner`, in logical pixels.
//!
//! See: docs/features/bar.md

/// xdg_positioner parameters (pure, tested): anchor rect from the cells, size in logical px,
/// anchor bottom-left, gravity bottom-right, constraint adjustment slide-x + flip-y + resize-y.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Placement {
    pub anchor_x: i32,
    pub anchor_width: i32,
    pub bar_height: i32,
    pub width: i32,
    pub height: i32,
}

impl Placement {
    /// The anchor rect moved into a band that sits `inset` px inside its surface from the left
    /// (`halo`) and `top` px from the top (`halo`, `notch`).
    pub fn inside(self, (inset, top): (u32, u32)) -> Self {
        let (inset, top) = (i32::try_from(inset).unwrap_or(0), i32::try_from(top).unwrap_or(0));
        Self { anchor_x: self.anchor_x + inset, bar_height: self.bar_height + top, ..self }
    }
}
