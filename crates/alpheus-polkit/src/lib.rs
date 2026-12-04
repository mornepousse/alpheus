//! The resident authentication agent of alpheus: it registers with polkitd on the system bus,
//! holds each `BeginAuthentication`, starts the prompt with the request on its stdin and replies
//! when the prompt exits.
//!
//! Never:
//! - open a Wayland connection, load a font or start a thread or a timer: the resident sleeps in
//!   one `poll` with no timeout;
//! - log or `Debug` anything of a request (action, message, cookie, identities, paths).
//!
//! See: docs/superpowers/specs/2026-12-03-polkit-agent-design.md.

pub mod agent;
pub mod log;
pub mod prompt;
pub mod register;
pub mod run;
