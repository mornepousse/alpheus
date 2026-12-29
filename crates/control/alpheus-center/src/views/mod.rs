//! Each tab drawn: its rows or its own screen, and the keys it names at the foot.

pub(crate) mod appearance;
pub(crate) mod bluetooth;
pub(crate) mod diagnostics;
pub(crate) mod displays;
pub mod home;
pub(crate) mod journal;
pub(crate) mod network;
pub(crate) mod power;
pub(crate) mod report_views;
pub(crate) mod settings;
pub(crate) mod sound;

#[cfg(test)]
mod tests;
