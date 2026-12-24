//! The daemon's side of the launcher socket: owner-only (0600, the peer's uid checked), read without
//! blocking, every request bounded by `launcher_ipc`'s limits and `REQUEST_DEADLINE`. Pure of calloop:
//! `glue/mod.rs` registers the descriptors, `launcher/host` keeps a dmenu client's `Pending`.
//!
//! See: docs/features/launcher.md ("How it is built").

pub mod conn;
pub mod glue;
pub mod limits;
pub mod pending;
pub mod progress;
pub mod server;
