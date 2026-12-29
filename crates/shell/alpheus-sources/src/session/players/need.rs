//! `Need`, what a change asks the D-Bus side to do next.

/// What a change asks the D-Bus side to do next.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Need {
    None,
    /// `Metadata` came invalidated (its name only): re-read it with one `Get` from this unique name.
    Metadata(String),
}
