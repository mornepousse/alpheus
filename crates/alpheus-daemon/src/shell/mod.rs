//! What every feature of the daemon shares and none owns: the guard, an overlay's plan, the socket,
//! the runner. Never a feature's state.
//!
//! See: docs/ARCHITECTURE.md ("Who may call whom").

pub mod debounce;
pub mod guard;
pub(crate) mod host;
pub mod overlay;
pub mod popup;
pub mod run;
pub mod socket;
