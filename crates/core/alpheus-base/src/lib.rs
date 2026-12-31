//! The daemon's plain helpers: nothing that names a feature, a surface, a bus or a protocol.

#![cfg_attr(not(test), deny(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::print_stderr))]

pub mod files;
pub mod log;
pub mod sys;
pub mod text;
pub mod width;
