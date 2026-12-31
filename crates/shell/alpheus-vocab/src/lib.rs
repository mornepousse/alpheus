//! Data that two crates both need and neither owns: types, constants and tiny accessors.
//!
//! No logic, no I/O, nothing that names a feature, a surface, a bus or a paint type.
//!
//! The vocabulary the daemon's parts share: data that crosses from one part to another and that
//! neither side defines. The views the bar paints, the asks one feature sends another, and the
//! few types every popup names.
//!
//! Never: hold logic. A type here is a plain struct or enum with constructors and tiny pure
//! accessors; what decides something lives with its caller. It names only std, `alpheus_common`,
//! `alpheus_base` and `alpheus_config`.
//! See: docs/ARCHITECTURE.md
#![deny(unreachable_pub)]
#![cfg_attr(not(test), deny(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::print_stderr))]

pub mod media;
pub mod notify;
pub mod popup;
pub mod power;
pub mod privacy;
pub mod quick;
pub mod shield;
pub mod timer;
