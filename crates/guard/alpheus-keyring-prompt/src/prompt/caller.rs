//! `Caller`, a prompt's callback: who asked, and the object it exports.

/// A prompt's callback: the caller's unique bus name and the object it exports.
#[derive(Clone, PartialEq)]
pub struct Caller {
    pub name: String,
    pub path: String,
}
