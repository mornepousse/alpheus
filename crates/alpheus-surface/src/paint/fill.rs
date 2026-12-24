//! `Fill`, what is painted for one cell's background.

use alpheus_common::theme::rgb::Rgb;

/// What `fill_cells` paints for one cell's background.
#[derive(Debug, Clone, Copy)]
pub enum Fill {
    /// Nothing: the surface shows.
    None,
    /// `ink` over the cell's columns and the band's whole height.
    Whole(Rgb),
    /// `ink` over the cell's columns cut to the physical x span `x` and the rows `y` (a block's).
    Within { ink: Rgb, x: (u32, u32), y: (u32, u32) },
}
