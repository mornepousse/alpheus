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

// The `testing` feature of the moved readers is declared by the crate that takes them; until then
// the cfg names a feature this manifest lacks. Delete this line with the move.
#![allow(unexpected_cfgs)]

pub use alpheus_paint::memory;
pub use alpheus_surface::{deadline, keys, retired};
pub mod actions;
pub mod appearance;
pub mod background;
pub mod backlight;
pub use alpheus_common::radios::{kbd_backlight, rfkill};
mod bar_pointer;
pub use alpheus_base::clock;
pub use alpheus_compositor::compositor;
pub use alpheus_config::config;
pub mod features;
pub mod grid;
pub mod icons;
pub mod layout;
pub mod list;
pub mod lock;
pub use alpheus_base::log;
pub mod modules;
pub mod painter;
pub mod pipewire;
pub mod placement;
pub mod segments;
pub mod session;
pub mod session_bus;
pub mod shell;
pub mod sources;
pub mod startup;
pub mod state;
pub use alpheus_base::state_file;
pub mod system;
pub mod tooltips;
pub mod watch;
pub mod wayland;
