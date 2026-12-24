//! The pixels of a capture: the frame, its formats, the output's turn and scale, a rectangle, the PNG.

pub mod encode;
pub mod format;
pub mod frame;
pub mod rect;
pub mod transform;

#[cfg(test)]
mod tests;
