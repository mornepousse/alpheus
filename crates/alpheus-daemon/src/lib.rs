//! alpheus-daemon: the resident daemon (`alpheus-demon`) and the client that talks to it
//! (`alpheus-launch`).
//!
//! A pure state (`state::Bar`) changed by messages, sources that send them from their own threads,
//! and a grid of cells drawn by cosmic-text into one layer-shell surface per screen. Each feature
//! is a folder; the files beside this one are the core they share. The crate is a library so that
//! the tests can reach every part of it, and the two binaries are three lines each.
//!
//! See: docs/ARCHITECTURE.md (the codemap and the rules), docs/tour.md (one event from end to end),
//! docs/features/README.md (one page per feature), docs/SCOPE.md (sub-project 2).

pub use alpheus_bar::actions;
pub use alpheus_paint::memory;
pub use alpheus_surface::{deadline, keys, retired};
pub mod appearance;
pub use alpheus_common::radios::{kbd_backlight, rfkill};
mod bar_pointer;
pub use alpheus_base::clock;
pub use alpheus_compositor::compositor;
pub use alpheus_config::config;
pub mod features;
pub use alpheus_bar::grid;
pub mod lock;
pub use alpheus_bar::segments;
pub use alpheus_bar::session;
pub use alpheus_base::log;
pub use alpheus_session_bus::session_bus;
pub mod shell;
pub mod sources;
pub mod startup;
pub use alpheus_bar::state;
pub use alpheus_base::state_file;
pub use alpheus_sources::system;
pub mod watch;
pub mod wayland;
