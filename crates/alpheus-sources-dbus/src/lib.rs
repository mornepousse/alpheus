//! The system bus readers: NetworkManager, UPower, BlueZ, power profiles and systemd's units.
//!
//! The battery charge-limit core lives here too.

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
// crates above. Declared once per case: the ratchets' file walker reads a `#[cfg(test)] mod` line.
#[cfg(test)]
pub mod fake;
#[cfg(all(not(test), feature = "testing"))]
pub mod fake;
