//! The resources: the reader of /proc and /sys, and the samples the bar keeps.

pub mod gpu_busy;
pub mod history;
pub mod net_rate;
pub mod reader;
pub mod readings;
pub mod sample;

#[cfg(test)]
mod tests;
