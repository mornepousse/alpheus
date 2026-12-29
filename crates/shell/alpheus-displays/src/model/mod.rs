//! Head model of the output protocol, pure: what a head is, how its modes resolve, and its diff.
//! It covers identity, mode resolution in whole Hz, the DisplayLink 120 Hz
//! cap, conversion to the shared `Output` and the no-op diff. Pure: the protocol side is `wlr/mod.rs`.

pub mod head;
pub mod head_mode;
pub mod resolve;
pub mod target;

#[cfg(test)]
mod tests;
