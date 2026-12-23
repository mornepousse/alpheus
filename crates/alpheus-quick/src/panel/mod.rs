//! The open panel's state: what it reads, what a key, a click or the wheel does to it, and what it asks for.

pub mod backlight;
pub mod dnd_read;
pub mod due;
pub mod focus;
pub mod live;
pub(crate) mod more;
pub mod question;
pub mod quick;
pub mod quick_action;
pub mod taken;

// The front doors: what another feature's glue (the popup shell) names.
pub use focus::focus_of;
pub use quick::Quick;

#[cfg(test)]
mod tests;
