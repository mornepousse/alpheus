//! The captive portal (`docs/features/bar.md`, the network module), as a pure machine.
//! It gives one `Wi-Fi login needed` bubble per portal
//! episode, whose click opens the login page. It is fed by the `NetState` the network
//! reader already produces; the wiring that carries out its orders is in `app.rs`.
//!
//! Never: open anything without the click, read or keep an SSID, a password or a link's name (the
//! URL is NetworkManager's own check address, kept only while in portal state), log the URL.
//!
//! See: docs/features/network.md.

pub mod episode;
pub mod login;
pub mod order;

// What the daemon names from outside the portal's own glue (the root's routes).
pub use login::bubble;
pub use order::Order;

#[cfg(test)]
mod tests;
