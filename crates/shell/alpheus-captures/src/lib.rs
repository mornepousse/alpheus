//! The captures' pure half: the flow of one capture, the frame and the models around it.
//!
//! It holds the flow, the frame and its maths, the paths, the delivery, the selector's and the
//! picker's models, the recorder and the external tools.
#![cfg_attr(not(test), deny(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::print_stderr))]

pub mod output;
pub mod pick;
pub mod pixels;
pub mod request;
pub mod select;
pub mod steps;
