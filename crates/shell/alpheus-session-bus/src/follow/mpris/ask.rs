//! `Ask`, what one of the MPRIS consumer's calls was for.

/// What one of the consumer's calls was for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Ask {
    /// The startup ListNames; true for a second attempt (a lost one is asked again once).
    List(bool),
    /// GetNameOwner of this well-known name (the startup inventory); true for a second attempt.
    Owner(String, bool),
    /// GetAll(Player) on this unique name.
    State(String),
    /// Get(root, Identity).
    Identity(String),
    /// Get(Player, Metadata), after an invalidation.
    Metadata(String),
    /// Get(Player, Position): the popup opened, or the track or status changed while it is open.
    Position(String),
}
