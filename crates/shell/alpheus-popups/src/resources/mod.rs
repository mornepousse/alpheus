//! The resources popup's pure half: the rows it draws, the graphs' series, and its keys.
//!
//! Never: read a file or a clock, start a thread or a command, or panic; everything is handed in as
//!   arguments.
//! See: docs/features/resources.md, docs/decisions.md ("The resources history is kept always, as whole
//!   samples")

pub mod figure;
pub mod layout;
pub mod popup;
pub mod resources_action;
pub mod series;

#[cfg(test)]
mod tests;
