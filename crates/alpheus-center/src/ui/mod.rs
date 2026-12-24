//! The control center's frame and the controls every tab draws with.

pub(crate) mod controls;
pub(crate) mod digits;
pub mod draw;
pub mod hit;
pub mod hit_map;
pub mod ink;
pub(crate) mod overlays;
pub mod rail;
pub mod render;
pub(crate) mod row;

#[cfg(test)]
pub(crate) mod testing;
#[cfg(test)]
mod tests;
