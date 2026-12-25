//! What the process does to itself and learns of where it runs.
//!
//! Its protections against dumps, its stop signals, whether it has a terminal, and which
//! compositor its session runs.

pub mod compositor;
pub mod harden;
pub mod shutdown;
pub mod terminal;

#[cfg(test)]
mod tests;
