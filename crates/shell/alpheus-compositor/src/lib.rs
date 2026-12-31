//! The normalised compositor model and the four sessions that read it: Hyprland, niri, Mango, Sway.

#![cfg_attr(not(test), deny(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::print_stderr))]

pub mod models;
pub mod sessions;
pub mod state;
