//! The control channel of the managed control-center window: a socket and a lock file.
//!
//! Per window, a socket the managed
//! `alpheus` serves (the daemon sends it a tab or tool switch) and a lock file it holds while a
//! child tool runs (the daemon asks whether the window is busy). Both are named by a token the
//! daemon picks before it spawns the window.
//!
//! Never:
//! - wait: `send` is a nonblocking connect and write, a full backlog or no listener is `false`;
//! - trust a peer of another user, or wait on a silent one past `READ_WAIT`;
//! - build a path from a token that fails `token_ok`;
//! - log or send anything but the request's fixed words.
//!
//! See: docs/features/control-center.md.

pub mod busy;
pub mod send;
pub mod server;
pub mod show;
pub mod token;

#[cfg(test)]
mod send_tests;
#[cfg(test)]
mod tests;
