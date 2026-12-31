//! The outputs' model and the decisions of the displays control: heads, modes, targets, profiles and the trial. No Wayland.

#![cfg_attr(not(test), deny(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::print_stderr))]

pub mod control;
pub mod model;
