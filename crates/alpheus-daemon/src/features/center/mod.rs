//! The managed control-center window, the daemon's half: the terminal it starts and ends (`run`)
//! and the `App`'s part (`app`). What a press does is decided in `press`, the pure half.
//!
//! Never: name a window that is not ours (the child's end is the only proof a window is ours).
//! See: docs/features/control-center.md ("The managed window (the daemon's half)")

mod app;
mod press;
mod run;

pub(crate) use run::{Center, Setup};

use press::{GRACE, Seen, Step, managed_argv, press};

#[cfg(test)]
mod tests;
