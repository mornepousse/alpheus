//! alpheus-pinentry: the pinentry gpg-agent starts for a PIN or a passphrase, drawn with the shared
//! alpheus card. The Assuan line protocol is written by hand (`assuan`), the session's state is
//! pure (`session`), the program around them is `app`.
//!
//! Never:
//! - log or `Debug` anything gpg-agent sends (descriptions, titles, key info);
//! - keep a PIN anywhere but in `alpheus_card::secret::Secret`.
//!
//! See: docs/superpowers/specs/2026-12-05-keyring-prompt-design.md, "alpheus-pinentry".

pub mod app;
pub mod assuan;
pub mod log;
pub mod session;
