//! The box of the surface: 87 × 26 cells where the output has room, fewer where it has not, and
//! the pixel sizes that go with them.

use alpheus_paint::fonts::Fonts;
use alpheus_paint::frame::Frame;
use alpheus_paint::overlay::{box_size, cell_under_fitted, output_cells};

/// The box's size in cells: the classic layout of `ui` (its minimum is 80 × 24, so it never
/// gets a smaller one unless the output itself is smaller).
pub const CELLS: (u16, u16) = (87, 26);

/// `CELLS` per axis, or the `fit` the output leaves if that is smaller.
pub fn box_cells(fit: (u16, u16)) -> (u16, u16) {
    (CELLS.0.min(fit.0), CELLS.1.min(fit.1))
}

/// The box for one output at one scale.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BoxGeometry {
    pub cells: (u16, u16),
    pub frame: Frame,
    /// Physical px.
    pub advance: f32,
    /// Physical px.
    pub row_height: u32,
    pub scale: i32,
    /// Logical px of the layer surface.
    pub size: (u32, u32),
}

impl BoxGeometry {
    /// The frame as it is painted inside the surface: the room the cells leave over is shared
    /// evenly between the sides (what the painter and `cell_at` both use).
    pub fn painted_frame(&self) -> Frame {
        let e = self.scale.max(1) as u32;
        self.frame.fitted(self.cells, self.advance, self.row_height, (self.size.0 * e, self.size.1 * e))
    }
}

/// The box on an output of `output_logical` px at `scale`: the cells that fit once the frame has
/// taken its room, at most `CELLS`.
pub fn geometry(fonts: &mut Fonts, output_logical: (u32, u32), scale: i32) -> BoxGeometry {
    let scale = scale.max(1);
    let e = scale as u32;
    let frame = fonts.frame(scale);
    let advance = fonts.advance(scale);
    let row_height = fonts.height * e;
    let (extra_w, extra_h) = frame.extra();
    let room = (output_logical.0.saturating_sub(extra_w.div_ceil(e)), output_logical.1.saturating_sub(extra_h.div_ceil(e)));
    let cells = box_cells(output_cells(room.0, room.1, advance, row_height, scale));
    let size = box_size(cells.0, cells.1, advance, row_height, scale, &frame);
    BoxGeometry { cells, frame, advance, row_height, scale, size }
}

/// The cell under a pointer at (`x`, `y`) logical px of the surface; None in the frame's room.
pub fn cell_at(x_logical: f64, y_logical: f64, g: &BoxGeometry) -> Option<(u16, u16)> {
    cell_under_fitted(x_logical, y_logical, g.scale, g.advance, g.row_height, &g.frame, g.cells, g.size)
}

#[cfg(test)]
mod tests;
