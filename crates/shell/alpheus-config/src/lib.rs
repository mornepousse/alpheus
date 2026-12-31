//! Every config struct and its parser.
//!
//! Nothing here acts on a config, and nothing names a feature, a surface, a bus or a protocol.
#![cfg_attr(not(test), deny(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::print_stderr))]

pub mod bar;
pub mod commands;
pub mod launcher;
pub mod modules;
pub mod notify;
pub mod panels;
pub mod retired;
pub mod tools;
pub mod wallpaper;

#[cfg(test)]
mod tests;
