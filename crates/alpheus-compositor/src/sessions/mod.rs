//! The sockets: each compositor's session, which publishes the state its model gives, and the peer's pid.

pub mod hypr;
pub mod mango;
pub mod niri;
pub mod peer;
pub mod sway;

#[cfg(test)]
mod tests;
