//! `KeyMgmt`, what the code says the network needs.

/// What the code says the network needs.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum KeyMgmt {
    None,
    Wep,
    Wpa,
}
