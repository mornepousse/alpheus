//! The authentication card of alpheus-polkit: the helper's line protocol and the identities a
//! request may use; the card itself (rows, drawing, password field and buffer) is `alpheus-card`.
//!
//! Never:
//! - log or `Debug` anything of a request or of what the helper says;
//! - keep a password anywhere but in `alpheus_card::secret::Secret`.
//!
//! See: docs/features/polkit.md.

pub mod card;
pub mod helper;
pub mod log;
