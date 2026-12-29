//! The scheduled power off: the shutdown, its steps and its choices, and whether the session is locked.

pub mod lockscreen;
pub mod shutdown;
pub mod shutdown_choice;
pub mod shutdown_step;

// The front door of the countdown: what another feature's glue (the Tools menu) names.
pub use shutdown_choice::{ShutdownChoice, choice_of};

#[cfg(test)]
mod tests;
