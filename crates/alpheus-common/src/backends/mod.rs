//! One interface (trait) per domain; v1 implementation = existing tools
//! called through the injectable executor. A D-Bus backend will be able to
//! replace an implementation without touching `ui`.
//!
//! Never:
//! - talk to a service directly: each domain is a trait, and v1 calls the tool the desktop already
//!   has through the executor, so a D-Bus implementation can replace one without touching the UI;
//! - run a state-changing command in a test: the fake executor answers instead
//!   (AGENTS.md's list).
//!
//! See: docs/ARCHITECTURE.md ("The foundation and the client"), docs/features/control-center.md
//! (the tabs these serve), docs/install.md (the tools each one needs).

pub mod airplane;
pub mod battery;
pub mod bluetooth;
pub mod brightness;
pub mod daemon;
pub mod diagnostics;
pub mod displays;
pub mod energy;
pub mod env;
pub mod error;
pub mod kbd;
pub mod network;
pub mod night;
pub mod notifications;
pub mod portal;
pub mod power;
pub mod result;
pub mod set;
pub mod settings;
pub mod shield;
pub mod sound;

#[cfg(test)]
mod tests;
