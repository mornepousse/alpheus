//! The connected network: its profile and password read through `nmcli`, and the `WIFI:` payload made of them.

pub mod key_mgmt;
pub mod nm;
pub mod payload;
pub mod profile;
pub mod refusal;

#[cfg(test)]
mod tests;
