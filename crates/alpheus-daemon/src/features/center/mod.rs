//! The managed control-center window, the daemon's half: the terminal it starts and ends.
//!
//! The terminal is in `run`, the `App`'s part in `app`. What a press does is decided in
//! `alpheus_settings::center`, the pure half.
//!
//! Never: name a window that is not ours (the child's end is the only proof a window is ours).
//! See: docs/features/control-center.md ("The managed window (the daemon's half)")

mod app;
#[cfg(test)]
mod focus_tests;
mod run;

pub(crate) use run::{Center, Setup};

use alpheus_settings::center::{
    argv::managed_argv,
    press::press,
    seen::{GRACE, Seen},
    step::Step,
};

#[cfg(test)]
mod tests;
