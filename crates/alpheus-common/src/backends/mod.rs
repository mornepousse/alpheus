//! The backends the daemon and the control center share: the readers both use, and the client of
//! the daemon's socket. The control center's own are in `alpheus-center`.
//!
//! Never:
//! - talk to a service directly: each domain is a trait, and v1 calls the tool the desktop already
//!   has through the executor, so a D-Bus implementation can replace one without touching the UI;
//! - run a state-changing command in a test: the fake executor answers instead
//!   (AGENTS.md's list).
//!
//! See: docs/ARCHITECTURE.md ("The foundation and the client"), docs/features/control-center.md
//! (the tabs these serve), docs/install.md (the tools each one needs).

pub mod bluetooth;
pub mod daemon;
pub mod error;
pub mod network;
pub mod power;
pub mod result;
pub mod sound;

#[cfg(test)]
mod tests;
