//! The cells of a boxed surface: how many fit, the box they make, the one under a point.

use crate::border::frame::Frame;

/// Logical size assumed when no output announced one (never seen on a real
/// compositor; keeps the box sane rather than zero-sized).
pub const FALLBACK_OUTPUT_SIZE: (u32, u32) = (1280, 720);

/// One row is this many eighths: the unit of the vertical nudge of a row (`list::Boxed`).
pub const EIGHTHS: i32 = 8;

/// Number of cells in a physical width.
pub fn columns(width_phys: u32, advance: f32) -> u16 {
    if advance <= 0.0 {
        return 0;
    }
    ((width_phys as f32 / advance).floor() as u32).min(u32::from(u16::MAX)) as u16
}

/// Output grid in cells (for view::layout) from its logical size.
pub fn output_cells(width: u32, height: u32, advance_phys: f32, row_height: u32, scale: i32) -> (u16, u16) {
    let e = scale.max(1) as u32;
    let columns = columns(width * e, advance_phys);
    let rows = (height * e).checked_div(row_height).map_or(0, |r| r.min(u32::from(u16::MAX)) as u16);
    (columns, rows)
}

/// Logical px size of a box of cells and its frame: the width rounded UP (never cut the last
/// column), whole rows of `row_height` physical px.
pub fn box_size(columns: u16, rows: u16, advance_phys: f32, row_height: u32, scale: i32, frame: &Frame) -> (u32, u32) {
    let e = scale.max(1) as u32;
    let (extra_w, extra_h) = frame.extra();
    let width_phys = (f32::from(columns) * advance_phys).ceil() as u32 + extra_w;
    (width_phys.div_ceil(e), (u32::from(rows) * row_height + extra_h).div_ceil(e))
}

/// Pointer position (logical px) → the (column, row) of the `cells` box's cells under it; None in
/// the frame's margin (and past the last cell), where no cell is.
pub fn cell_under(x: f64, y: f64, scale: i32, advance_phys: f32, row_height: u32, frame: &Frame, cells: (u16, u16)) -> Option<(u16, u16)> {
    let e = f64::from(scale.max(1));
    let (px, py) = (x * e - f64::from(frame.side), y * e - f64::from(frame.top));
    if px < 0.0 || py < 0.0 || advance_phys <= 0.0 || row_height == 0 {
        return None;
    }
    let column = (px / f64::from(advance_phys)).floor();
    let row = (py / f64::from(row_height)).floor();
    (column < f64::from(cells.0) && row < f64::from(cells.1)).then_some((column as u16, row as u16))
}

/// `cell_under` on the frame as it is PAINTED: `paint_boxed` refits `frame` inside the surface
/// (`size`, logical px) so the room the cells leave over is shared evenly between the sides, and the
/// pointer must be resolved against that same refitted frame, never the raw one (the two drift at
/// scale 3, where the logical rounding leaves px over). The popups and the launcher box both hit-test
/// through here. (`cell_and_eighth_under_fitted` also tells where in its row the pointer is.)
#[expect(clippy::too_many_arguments, reason = "the pointer, the scale and the frame's measures a hit test needs")]
pub fn cell_under_fitted(
    x: f64,
    y: f64,
    scale: i32,
    advance_phys: f32,
    row_height: u32,
    frame: &Frame,
    cells: (u16, u16),
    size: (u32, u32),
) -> Option<(u16, u16)> {
    let e = scale.max(1) as u32;
    let frame = frame.fitted(cells, advance_phys, row_height, (size.0 * e, size.1 * e));
    cell_under(x, y, scale, advance_phys, row_height, &frame, cells)
}

/// `cell_under_fitted`, and the eighth (`0..EIGHTHS`) of the cell's row the pointer is on: the
/// largest `k` such that a row nudged `k` eighths starts at or above the pointer's physical pixel
/// row, the painter's own rounding (`floor(k * row_height / 8)`), so a click lands on the row drawn
/// under it.
#[expect(clippy::too_many_arguments, reason = "the pointer, the scale and the frame's measures a hit test needs")]
pub fn cell_and_eighth_under_fitted(
    x: f64,
    y: f64,
    scale: i32,
    advance_phys: f32,
    row_height: u32,
    frame: &Frame,
    cells: (u16, u16),
    size: (u32, u32),
) -> Option<(u16, u16, u8)> {
    let e = scale.max(1) as u32;
    let frame = frame.fitted(cells, advance_phys, row_height, (size.0 * e, size.1 * e));
    let (column, row) = cell_under(x, y, scale, advance_phys, row_height, &frame, cells)?;
    let depth = (y * f64::from(e) - f64::from(frame.top)).floor() as u32 - u32::from(row) * row_height;
    let eighth = ((EIGHTHS as u32 * (depth + 1)).div_ceil(row_height) - 1).min(EIGHTHS as u32 - 1);
    Some((column, row, eighth as u8))
}
