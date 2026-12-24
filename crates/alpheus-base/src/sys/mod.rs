//! The system under the daemon: its raw calls, its clock, its file watch, and the commands started
//! on it (the argv template, the executor that never blocks).

pub mod argv;
pub mod calls;
pub mod clock;
pub mod inotify;
pub mod nonblocking;

#[cfg(test)]
mod tests;
