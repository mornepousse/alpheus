//! alpheus-daemon: the resident daemon (`alpheus-demon`) and the client that talks to it
//! (`alpheus-launch`).
//!
//! A pure state (`state::bar::Bar`) changed by messages, sources that send them from their own threads,
//! and a grid of cells drawn by cosmic-text into one layer-shell surface per screen. Each feature
//! is a folder; the files beside this one are the core they share. The crate is a library so that
//! the tests can reach every part of it, and the two binaries are three lines each.
//!
//! See: docs/ARCHITECTURE.md (the codemap and the rules), docs/tour.md (one event from end to end),
//! docs/features/README.md (one page per feature), docs/SCOPE.md (sub-project 2).

#![cfg_attr(not(test), deny(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::print_stderr))]

pub mod appearance;
mod bar_pointer;
pub mod features;
pub mod lock;
pub mod shell;
pub mod sources;
pub mod startup;
pub mod watch;
pub mod wayland;
