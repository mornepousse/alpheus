//! Painting a grid of cells, and a boxed surface, into a shared-memory buffer.
//!
//! The pieces both the bar and the lock draw with: a tint resolved to a role's colour, the cell
//! backgrounds and glyphs of a grid, a box's shapes, rows, lines and graphs and its frame. What
//! only the bar's styles need (blocks, decorations, the per-style passes) stays in the daemon.
//!
//! Never:
//! - paint with anything but the theme's roles, which callers pass in;
//! - grow without bound: the glyph cache and the font database are `alpheus-paint`'s, capped;
//! - allocate per frame.
//!
//! See: docs/ARCHITECTURE.md ("The core"), docs/features/themes.md (the roles and the hues).

mod boxes;
pub mod color;
pub mod fill;
pub mod grid_paint;
pub mod on_block;
pub mod pieces;
pub mod plot;
pub mod round;
pub mod shapes;

#[cfg(test)]
mod tests;
