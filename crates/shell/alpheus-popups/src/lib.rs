//! The pure halves of three popups: the calendar's month, the resources rows and the power menu.

#![cfg_attr(not(test), deny(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::print_stderr))]

pub mod calendar;
pub mod power;
pub mod resources;
