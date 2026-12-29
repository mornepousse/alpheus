//! `Prop`, one D-Bus value as the readers take it.

use crate::wire::props::Props;

#[derive(Debug, Clone, PartialEq)]
pub enum Prop {
    Bool(bool),
    /// Every integer type (y, n, q, i, u, x, t).
    Int(i64),
    Float(f64),
    Str(String),
    Path(String),
    Paths(Vec<String>),
    Bytes(Vec<u8>),
    /// An array of dictionaries (`aa{sv}`), each read like a GetAll reply, at most
    /// `dbusrs_bus::MAX_DICTS`: power-profiles-daemon's `Profiles`.
    Dicts(Vec<Props>),
    /// Anything else (dictionaries, string arrays…): never read by the bar.
    Other,
}
