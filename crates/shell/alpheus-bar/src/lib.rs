//! What the bar paints and how a command is started, one folder per role.
//!
//! Its state and messages, the modules' table, the layout, the segments, the clicks' actions, the tooltips, the
//! placement, the painter and the background.
#![cfg_attr(not(test), deny(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::print_stderr))]

pub mod input;
pub mod launch;
pub mod layout;
pub mod paint;
pub mod state;
#[cfg(test)]
mod test_config;
pub mod widgets;
