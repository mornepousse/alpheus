//! The pieces every overlay surface is made of: its grid, its decisions, its box and its scrim.
//!
//! An overlay is the launcher's box, the notepad's, the control center's. The pieces are the output's cell grid, the redraw and configure decisions, the pool's size, the box's size and
//! hit test in cells, and the scrim: transparent to catch a click outside, or dimming the output.
//!
//! All pure but `Scrim`, which owns a layer surface and a viewport; what drives them (the
//! surface's own state, the event loop) stays in each program.
//!
//! See: docs/ARCHITECTURE.md ("The core").

pub mod cells;
pub mod redraw;
pub mod repeat;
pub mod scrim;
pub mod scrim_fill;

#[cfg(test)]
mod tests;
