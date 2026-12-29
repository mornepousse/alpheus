//! The system under the daemon: its raw calls, its clock, its file watch, and its commands.
//!
//! The commands started on it go through the executor that never blocks.

pub mod calls;
pub mod clock;
pub mod inotify;
pub mod nonblocking;

#[cfg(test)]
mod tests;
