//! `ActError`, why a call on BlueZ did not succeed.

/// Why a call did not succeed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ActError {
    /// BlueZ (or the bus) answered this D-Bus error name.
    Remote(String),
    /// BlueZ is not there, or the connection went: the action ends silently.
    Gone,
}
