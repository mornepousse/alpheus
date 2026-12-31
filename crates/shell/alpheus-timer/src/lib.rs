//! The focus timer's pure half: the timer model, its popup, the shutdown countdown and the wiring's steps.
//! The model is the countdown, Pomodoro and stopwatch; the steps are those the wiring takes.
#![cfg_attr(not(test), deny(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::print_stderr))]

pub mod focus;
pub mod popup;
pub mod poweroff;
pub mod steps;
