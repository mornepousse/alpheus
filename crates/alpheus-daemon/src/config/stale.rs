//! A saved value that was not applied.

/// A saved value that was not applied, and the words of the check that refused it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Stale {
    pub key: &'static str,
    pub words: String,
}
