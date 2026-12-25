//! What the bar knows about the compositor, whichever it is, as one normalized state.
//!
//! Workspaces, windows per workspace, urgency, active window, keyboard layout and mode. `hypr`, `niri`, `mango` and `sway`
//! translate their compositor into this normalized state; the rest of the
//! daemon only ever sees this one.

pub mod compositor_state;
#[cfg(any(test, feature = "testing"))]
pub mod example;
pub mod nesting;
pub mod toplevel;
pub mod window;
pub mod workspace;

#[cfg(test)]
mod tests;
