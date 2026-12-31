//! What was typed: the command line read into an `Invocation`, and the usage text.

pub mod end_arg;
pub mod invocation;
mod options;
mod osd_arg;
pub mod parse;
pub mod timer;
pub(crate) mod usage;

#[cfg(test)]
mod tests;
