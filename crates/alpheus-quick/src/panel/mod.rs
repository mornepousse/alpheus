//! The open panel's state: what it reads, what a key, a click or the wheel does to it, and what it asks for.

pub mod dnd_read;
pub(crate) mod more;
pub mod quick;
pub mod taken;
pub mod types;

// The front doors: what another feature's glue (the popup shell) names.
pub use quick::Quick;
pub use types::focus_of;

#[cfg(test)]
mod tests;
