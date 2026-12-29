//! The painter's tests, one file per tested file; `support` holds what they share.

mod background;
/// A frame repainted in columns is the frame painted whole, under every style.
mod bar_frame;
mod bar_geometry;
pub(in crate::paint) mod bar_shapes;
mod decorations;
/// Whole-frame checksums of a flat bar, an island bar and a boxed panel.
mod frames;

mod graphs;
mod halo;
mod joins;

/// Rows, shapes and separators nudged by eighths of a row, and the overlay of rows.
mod nudge;

/// The painter itself: tints, frames, glyph shaping, the font inventory, the flat and underline bars.
mod painter;

/// The rounded shapes of a `Boxed` (cards, chips, the selection band, switches), painted under
/// its cells.
mod shapes;
mod split;
mod styles;
mod support;
mod surfaces;
