//! Colours: 16 named roles and 7 named hues shared by the daemon and the TUI.
//!
//! The roles are read from a colour file holding the 16. Independent of any display: the TUI converts to
//! ratatui colours (alpheus::theme), the daemon to pixels.
//!
//! Never:
//! - name a display library: the roles are plain values, which the control center turns into
//!   ratatui colours and the daemon into pixels (`the_foundation_carries_no_display_dependency`);
//! - fail on a colour file: a missing or malformed key falls back with one log line
//!   (docs/features/themes.md).
//!
//! See: docs/features/themes.md, docs/configuration.md ("Roles", "Presets").

pub mod color_file;
pub mod contrast;
pub mod hues;
pub mod mode;
pub mod mode_file;
pub mod presets;
pub mod rgb;
pub mod roles;
pub mod saved;
pub mod settings;

#[cfg(test)]
mod tests;
