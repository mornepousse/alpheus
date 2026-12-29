//! alpheus-ipc: what the shell (the daemon, its client) and the control center share.
//!
//! The bytes they exchange are pinned by the golden fixtures of `tests/golden.rs`: a center
//! built at one version of this crate talks to a daemon built at another.
//!
//! See: docs/ARCHITECTURE.md ("Crates").

pub mod backends;
pub mod center_control;
pub mod config;
pub mod diagnostics;
pub mod displays;
pub mod dnd;
pub mod launcher_ipc;
pub mod radios;
pub mod wire;
