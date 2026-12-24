//! Each tab's own state and what its rows do.

pub mod appearance;
pub mod bluetooth;
pub mod diagnostics;
pub mod displays;
pub(crate) mod home;
pub mod journal;
pub(crate) mod network;
pub(in crate::app) mod power;
pub mod report_views;
pub mod settings;
pub(in crate::app) mod sound;

#[cfg(test)]
mod tests;
