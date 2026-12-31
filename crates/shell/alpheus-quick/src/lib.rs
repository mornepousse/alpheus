//! The quick settings panel's pure half: its rows, keys, drawing and details.
//!
//! The details are Wi-Fi, Bluetooth, VPN and Shield, and the battery panel.

#![cfg_attr(not(test), deny(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::print_stderr))]

pub mod details;
pub mod layout;
pub mod panel;
