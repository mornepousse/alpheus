//! The launcher drawn as rows of cells: every mode as the command panel's sheet (`panel`), the Tools
//! list below its root drawn here. A `Grid` written only through `Grid::write`; the painter copies it,
//! tests snapshot it. Numbers are in the coordinates of a one-cell ring, dropped by `render`.

mod binds;
pub mod box_layout;
pub mod click;
pub mod glyph_check;
mod hints;
pub mod icons;
mod panel;
pub mod render;
mod rows;
mod sheet;
#[cfg(test)]
mod tests;

pub use panel::{fit, model_rows, pane_lines, preview_area, preview_cells};
pub(crate) use rows::window_title;
