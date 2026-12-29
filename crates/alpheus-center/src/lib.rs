//! The `alpheus` crate: the terminal control center.
//!
//! `app` is the `App` and its logic (`app/center`: `App` itself, then `input`, `tabs` and `run` below it, which read its private fields), `state` the plain data every part reads, `ui` the frame and the shared controls, `views` each tab drawn, `look` the colours, the shape and the one
//! file the Theme tab writes, `run/tools` the hand-over of the terminal to a tool such as
//! wiremix, `run/worker` the thread that runs the backends, `input` the key table, and `fuzzy` the search used by the palette and the lists. `exec`, `config`, `backends`,
//! `diagnostics` and `displays` live in alpheus-common and are re-exported here: the center's code
//! names them `crate::displays::...`, its program and tests `alpheus_center::backends::...`.
//!
//! Never:
//! - launch a daemon or leave a process behind on exit (docs/decisions.md "The control center runs a fixed list of commands, and systemctl only to read, or to restart or clear a user unit").
//!
//! See: docs/features/control-center.md,
//! docs/decisions.md ("The control center runs a fixed list of commands, and systemctl only to read, or to restart or clear a user unit").

pub use alpheus_common::{backends, config, diagnostics, displays, exec};

pub mod app;
pub mod fuzzy;
pub mod input;
pub mod look;
pub mod run;
pub mod state;
pub mod ui;
pub mod views;
