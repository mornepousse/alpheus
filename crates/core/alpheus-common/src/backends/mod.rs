//! What every backend shares: the error a tool's answer becomes. The readers the daemon and the
//! control center both use are in `alpheus-ipc`, the control center's own in `alpheus-center`.
//!
//! See: docs/ARCHITECTURE.md ("The foundation and the client").

pub mod error;
pub mod result;

#[cfg(test)]
mod tests;
