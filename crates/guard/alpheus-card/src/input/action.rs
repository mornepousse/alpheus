//! `Action`, what a key means once the field has read it.

#[derive(Debug, PartialEq, Eq)]
pub enum Action {
    None,
    Redraw,
    Submit,
    Cancel,
    NextUser,
    /// The repeated new password differed: both entries are wiped, the first is asked again.
    Mismatch,
}
