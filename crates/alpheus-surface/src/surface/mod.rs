//! The control center drawn as a layer-shell surface: the ratatui frame `alpheus-center` draws,
//! turned into pixels by `alpheus-paint`.
//!
//! Never:
//! - touch `alpheus-center`'s state or drawing: the surface only reads the buffer `ui` draws;
//! - paint with a colour that is not the theme's (`colors`).
//!
//! See: docs/superpowers/specs/2026-11-28-control-center-surface-design.md.

pub mod backend;
pub mod colors;
pub mod geometry;
pub mod handover;
pub mod input;
pub mod run;
pub mod stop;
pub mod window;
