//! The focus timer itself: a countdown, a Pomodoro or a stopwatch.
//! It holds what a change makes of it, what it shows and what it keeps.

pub mod change;
pub mod chip;
pub mod end;
pub mod label;
pub mod lengths;
pub mod phase;
pub mod run;
pub mod saved;
pub mod text;
pub mod timer;

// The front door: what the daemon names from outside the timer's own glue (the popups' applier, the settings).
pub use change::Change;
pub use lengths::Lengths;

#[cfg(test)]
mod tests;
