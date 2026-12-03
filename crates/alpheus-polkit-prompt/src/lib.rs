//! The authentication card of alpheus-polkit: the helper's line protocol, the identities a
//! request may use, the password buffer and the field that edits it.
//!
//! Never:
//! - log or `Debug` anything of a request or of what the helper says;
//! - keep a password anywhere but in `secret::Secret`.
//!
//! See: docs/superpowers/specs/2026-12-03-polkit-agent-design.md.

pub mod app;
pub mod card;
pub mod conversation;
pub mod draw;
pub mod field;
pub mod helper;
pub mod helper_protocol;
pub mod identities;
pub mod log;
pub mod secret;
pub mod style;
