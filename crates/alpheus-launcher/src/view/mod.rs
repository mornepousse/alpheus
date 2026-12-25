//! The launcher drawn as rows of cells, every mode as the command panel's sheet.
//!
//! The sheet is `panel`; the Tools
//! list below its root is drawn here. A `Grid` written only through `Grid::write`; the painter copies it,
//! tests snapshot it. Numbers are in the coordinates of a one-cell ring, dropped by `render`.

mod binds;
pub mod box_layout;
pub mod click;
pub mod glyph_check;
mod hints;
pub mod icons;
pub mod panel;
pub mod render;
pub(super) mod rows;
mod sheet;
#[cfg(test)]
mod tests;
