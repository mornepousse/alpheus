//! The authentication card of alpheus-polkit: the helper's line protocol and the identities a
//! request may use; the card itself (rows, drawing, password field and buffer) is `alpheus-card`.
//!
//! Never:
//! - log or `Debug` anything of a request or of what the helper says;
//! - keep a password anywhere but in `alpheus_card::secret::Secret`.
//!
//! See: docs/superpowers/specs/2026-12-03-polkit-agent-design.md.

pub mod app;
pub mod conversation;
pub mod helper;
pub mod helper_protocol;
pub mod identities;
pub mod labels;
pub mod log;
