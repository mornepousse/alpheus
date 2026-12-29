//! What the `alpheus` program does: run the control center here, or ask the daemon for its window.
//! Here is a terminal, or `--terminal`; the daemon's window is for when there is no terminal.
//!
//! Never:
//! - read the environment: a `WAYLAND_DISPLAY` inherited over SSH must not turn a terminal into a
//!   request, so the choice is the terminal probe and the flag, nothing else;
//! - open a second window for a daemon that did not answer: it may have opened one.
//!
//! See: docs/cli.md (the TTY rule), docs/features/control-center.md.

pub mod ask;
pub mod cli;
pub mod mode;
pub mod outcome;

#[cfg(test)]
mod tests;
#[cfg(test)]
mod warning_tests;
