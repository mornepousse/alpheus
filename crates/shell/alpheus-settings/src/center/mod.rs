//! The managed control-center window, decided: what a press of any door does, and its command line.
//! A press is decided from what the daemon sees (`press`); the terminal's command line is `managed_argv`.
//!
//! Never: read the clock, a file or the compositor; name a window that is not ours (the child's end
//! is the only proof a window is ours).
//! See: docs/features/control-center.md ("The managed window (the daemon's half)")

pub mod argv;
pub mod press;
pub mod seen;
pub mod step;

#[cfg(test)]
mod tests;
