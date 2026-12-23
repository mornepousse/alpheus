//! What every feature of the daemon shares and none owns: the guard, an overlay's plan, the socket.
//! Never a feature's state. The runner every feature starts a program through is `alpheus_bar::launch::run`.
//!
//! See: docs/ARCHITECTURE.md ("Who may call whom").

pub mod debounce;
pub mod guard;
pub(crate) mod host;
pub mod overlay;
pub mod popup;
pub mod socket;
