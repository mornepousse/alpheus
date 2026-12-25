//! The system under the daemon: its raw calls, its clock, its file watch, and its commands.
//!
//! The commands started on it are the argv template and the executor that never blocks.

pub mod argv;
pub mod calls;
pub mod clock;
pub mod inotify;
pub mod nonblocking;

#[cfg(test)]
mod tests;
