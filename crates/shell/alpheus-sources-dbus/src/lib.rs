//! The system bus readers: NetworkManager, UPower, BlueZ, power profiles and systemd's units.
//!
//! The battery charge-limit core lives here too.

#![cfg_attr(not(test), deny(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::print_stderr))]

pub mod battery;
pub mod bluetooth;
pub mod machine;
pub mod nm;
pub mod session;
pub mod wire;

#[cfg(test)]
#[path = "../tests/support/busctl_wire.rs"]
mod busctl_wire;
// The fake bus, for this crate's tests and, through the `testing` feature, for the tests of the
// crates above. Declared once per case.
#[cfg(test)]
pub mod fake;
#[cfg(all(not(test), feature = "testing"))]
#[allow(clippy::expect_used, reason = "a test double: a broken scene must fail its test")]
pub mod fake;
