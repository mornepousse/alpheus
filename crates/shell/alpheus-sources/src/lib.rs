//! The readers below the buses: resources, backlight, sound and PipeWire, and source supervision.
//!
//! What the system sources say, normalised for the bar: the sound, the network, Bluetooth, the
//! power and the resources.
//!
//! Pure data. A source fills one of these (`sources/`), `state::bar::Bar` keeps it, `segments` draws it.
//! `Feed` is how a module tells "no reading yet" from "the service is down", so a module that has
//! lost its service keeps its last figure rather than disappearing. `Resources` also holds the
//! `History` of the last 60 samples, a fixed ring written in place, which is what the resources
//! popup's graphs read.
//!
//! Never:
//! - read anything: no file, no socket, no clock — the sources do that and hand the result in;
//! - grow with time: the history is a fixed ring of about 3.3 KB (`the_history_stays_small`), and
//!   nothing else here keeps a list that a session can lengthen;
//! - read a source that is down as a state (docs/decisions.md, "A source that is down is not a
//!   state").
//!
//! See: docs/ARCHITECTURE.md ("Sources: what feeds the loop"), docs/features/bar.md (what each
//! module shows), docs/features/resources.md (the ring and the graphs).

#![cfg_attr(not(test), deny(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::print_stderr))]

pub mod backlight;
pub mod bluetooth;
pub mod network;
pub mod panel_scope;
pub mod power;
pub mod resources;
pub mod session;
pub mod sound;
pub mod supervise;
