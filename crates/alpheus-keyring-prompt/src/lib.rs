//! alpheus-keyring-prompt: gcr's system prompter (`org.gnome.keyring.SystemPrompter`), so
//! gnome-keyring, oo7-daemon and every gcr client ask for a password on the shared alpheus card.
//! The secret exchange is `exchange`, the prompter's state is `prompter` over the prompt's
//! properties (`props`), `bus` serves it on the session bus, and `app` is the program around them.
//!
//! Never:
//! - log or `Debug` anything a caller sends (titles, descriptions, keyring names, bus names);
//! - keep a password or a key anywhere but in `alpheus_card::secret::Secret` or a wiped buffer.
//!
//! See: docs/superpowers/specs/2026-12-05-keyring-prompt-design.md, "alpheus-keyring-prompt".

pub mod app;
pub mod bus;
pub mod exchange;
pub mod log;
pub mod prompter;
pub mod props;
