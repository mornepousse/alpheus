//! The notifications family's pure halves, one module per leaf.
//! The leaves are the centre and its bubbles, do-not-disturb, the failed-units notice, the captive portal and the configuration errors.
#![cfg_attr(not(test), deny(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::print_stderr))]

pub mod config_errors;
pub mod dnd;
pub mod failed;
pub mod notify;
pub mod portal;
