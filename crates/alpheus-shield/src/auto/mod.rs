//! The automatic behaviours of the desktop (`docs/features/auto.md`), one pure machine each.
//!
//! Each is switched on by its own key
//! of `[auto]` and costing nothing while the key is absent: power saving, Shield on an untrusted Wi-Fi,
//! smart audio and the night light. One pure machine per behaviour, fed by the messages the daemon
//! already receives; the glue (`app.rs`) carries out what a machine orders.

pub mod auto_shield;
pub mod headset;
pub mod night;
pub mod order;
pub mod power_acts;
pub mod power_saver;

// The front door: what the daemon names from outside the automatic behaviours' own glue (the root's routes, the tools' test).
pub use order::Order;

#[cfg(test)]
mod tests;
