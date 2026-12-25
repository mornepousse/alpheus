//! The prompter's state, kept apart from the bus and the card.
//!
//! It holds its callers, what comes in, what goes out and the properties of a prompt.

pub mod answer;
pub mod caller;
pub mod input;
pub mod kind;
pub mod out;
pub mod prompter;
pub mod props;
pub mod variant;

#[cfg(test)]
mod tests;
