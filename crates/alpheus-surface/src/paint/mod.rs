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
mod color;
mod fill;
mod grid_paint;
mod on_block;
mod pieces;
mod plot;
mod round;
mod shapes;

pub use color::color;
pub use fill::Fill;
pub use grid_paint::GridPaint;
pub use on_block::{OnBlock, in_state};
pub use pieces::{Pieces, underlined};
pub use plot::{BODY_ALPHA, plot};
pub use round::{CLEAR, Px, fitted_radius, over, round_block, round_corners};
pub use shapes::{CARD_RADIUS, OFF_TRACK_ALPHA, row_y};

#[cfg(test)]
mod tests;
