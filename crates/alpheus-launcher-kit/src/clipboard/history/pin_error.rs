//! `PinError`, why an entry of the clipboard history was not pinned.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PinError {
    Full,
    Gone,
}
