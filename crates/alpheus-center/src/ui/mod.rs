//! The control center's frame and the controls every tab draws with.

mod appearance;
mod bluetooth;
pub(crate) mod controls;
mod diagnostics;
pub(crate) mod digits;
mod displays;
pub mod draw;
pub mod hit;
pub mod hit_map;
pub mod home;
pub mod ink;
mod journal;
mod network;
mod overlays;
mod power;
pub mod rail;
pub mod render;
mod report_views;
pub(crate) mod row;
mod settings;
mod sound;

#[cfg(test)]
pub(crate) mod testing;
#[cfg(test)]
mod tests;
