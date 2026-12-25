//! The bodies of the control center's feature replies, between the daemon and the center.
//!
//! The replies are `battery`, `night-light` and `shield-devices`, beside `displays::wire`.
//! Line-based, std only.
//! Every size is checked as it is read: the body, each line, the number of fields; an unknown
//! field, a field twice, a count past its cap or a value out of its range is refused, never
//! guessed at.
//!
//! Never:
//! - carry a text as it came: what a body writes is checked by its encoder and again by its
//!   decoder, so no configuration or tool output can add a field to a line-based body;
//! - add a dependency: std only, like the socket protocol it travels on.
//!
//! See: docs/cli.md (the verbs), docs/features/control-center.md.

pub mod battery;
pub mod fields;
pub mod lines;
pub mod night;
pub mod settings;
pub mod shield;
pub mod value;

#[cfg(test)]
mod tests;
