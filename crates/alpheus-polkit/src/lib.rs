//! The resident authentication agent of alpheus: it registers with polkitd and starts the prompt.
//!
//! It registers on the system bus,
//! holds each `BeginAuthentication`, starts the prompt with the request on its stdin and replies
//! when the prompt exits.
//!
//! Never:
//! - open a Wayland connection, load a font or start a thread or a timer: the resident sleeps in
//!   one `poll` with no timeout;
//! - log or `Debug` anything of a request (action, message, cookie, identities, paths).
//!
//! See: docs/features/polkit.md.

pub mod log;
pub mod polkitd;
pub mod process;
