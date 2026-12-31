//! The settings family's pure halves, one module per leaf: the saved settings and the managed window.
//! The saved settings are the file, its laying over bar.toml, what a change restarts, the launcher's and the theme's keys; the window's part is its press.
#![cfg_attr(not(test), deny(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::print_stderr))]

pub mod center;
pub mod settings;
